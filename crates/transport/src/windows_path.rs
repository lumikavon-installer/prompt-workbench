//! Fail-closed Windows AF_UNIX pathname inspection and cleanup.
//!
//! The caller must hold the service's exclusive lock before stale-path cleanup.
//! A reparse tag identifies a socket pathname, not whether a listener is alive.
//! No pathname is deleted through `remove_file`: the validated handle itself is
//! marked for deletion, so a replacement pathname is never the deletion target.
//!
//! Native API contracts:
//! - https://learn.microsoft.com/windows/win32/api/winbase/ns-winbase-file_attribute_tag_info
//! - https://learn.microsoft.com/windows/win32/api/winbase/ns-winbase-file_id_info
//! - https://learn.microsoft.com/windows/win32/api/fileapi/nf-fileapi-setfileinformationbyhandle

use std::{
    fs::{File, OpenOptions},
    io,
    os::windows::{fs::OpenOptionsExt, io::AsRawHandle},
    path::Path,
};
use windows_sys::Win32::{
    Storage::FileSystem::{
        FileAttributeTagInfo, FileDispositionInfo, FileIdInfo, GetFileInformationByHandleEx,
        SetFileInformationByHandle, DELETE, FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_REPARSE_POINT,
        FILE_ATTRIBUTE_TAG_INFO, FILE_DISPOSITION_INFO, FILE_FLAG_BACKUP_SEMANTICS,
        FILE_FLAG_OPEN_REPARSE_POINT, FILE_ID_INFO, FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE,
        FILE_SHARE_READ, FILE_SHARE_WRITE,
    },
    System::SystemServices::IO_REPARSE_TAG_AF_UNIX,
};

/// Identity of an inspected AF_UNIX reparse point on its volume.
///
/// Capture immediately after binding, retain in `Server`, and supply to cleanup
/// after the listener has closed. Do not infer identity from a pathname alone.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct SocketIdentity {
    volume_serial: u64,
    file_id: [u8; 16],
}

/// Inspect the final path component without traversing its reparse point.
/// Missing paths yield `None`; any non-socket, unsupported filesystem/API,
/// sharing violation, or permission failure returns an error without mutation.
pub(crate) fn inspect_socket(path: &Path) -> io::Result<Option<SocketIdentity>> {
    let Some(file) = open_path(path, false)? else {
        return Ok(None);
    };
    identity_from_handle(&file).map(Some)
}

/// Mark a validated AF_UNIX path for deletion using its own no-follow handle.
///
/// `expected = None` is only for stale-path recovery while holding the exclusive
/// service lock. `Some(identity)` is mandatory for cleanup of a bound listener.
/// A mismatch fails closed. `Ok(false)` means the pathname was already absent;
/// `Ok(true)` means Windows accepted deletion, which completes when remaining
/// handles close. Sharing violations are preserved rather than worked around.
///
/// Parent directories must already be trusted and access-controlled. The
/// no-follow flag protects the final component, not arbitrary ancestor junctions.
pub(crate) fn remove_socket(path: &Path, expected: Option<&SocketIdentity>) -> io::Result<bool> {
    let Some(file) = open_path(path, true)? else {
        return Ok(false);
    };
    let actual = identity_from_handle(&file)?;
    if expected.is_some_and(|identity| *identity != actual) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Socket pathname identity changed; replacement was preserved",
        ));
    }
    let disposition = FILE_DISPOSITION_INFO { DeleteFile: true };
    // SAFETY: `file` owns a live Windows HANDLE opened with DELETE access.
    // The pointer references the exact FILE_DISPOSITION_INFO type and byte size
    // required by FileDispositionInfo and remains valid throughout the call.
    let succeeded = unsafe {
        SetFileInformationByHandle(
            file.as_raw_handle(),
            FileDispositionInfo,
            (&disposition as *const FILE_DISPOSITION_INFO).cast(),
            std::mem::size_of::<FILE_DISPOSITION_INFO>() as u32,
        )
    };
    if succeeded == 0 {
        return Err(io::Error::last_os_error());
    }
    // Dropping this handle completes deletion if it is the last open handle.
    drop(file);
    Ok(true)
}

fn open_path(path: &Path, for_deletion: bool) -> io::Result<Option<File>> {
    let mut options = OpenOptions::new();
    options
        .access_mode(FILE_READ_ATTRIBUTES | if for_deletion { DELETE } else { 0 })
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS)
        .share_mode(
            FILE_SHARE_READ | FILE_SHARE_WRITE | if for_deletion { 0 } else { FILE_SHARE_DELETE },
        );
    // For deletion, deliberately omit FILE_SHARE_DELETE: a successful open
    // blocks concurrent rename/delete while this exact object is validated.
    // This may fail against an active listener, which is the safe outcome.
    match options.open(path) {
        Ok(file) => Ok(Some(file)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

fn identity_from_handle(file: &File) -> io::Result<SocketIdentity> {
    let mut attributes = FILE_ATTRIBUTE_TAG_INFO::default();
    // SAFETY: a valid owned handle and a correctly sized, writable native
    // FILE_ATTRIBUTE_TAG_INFO buffer are supplied for FileAttributeTagInfo.
    let succeeded = unsafe {
        GetFileInformationByHandleEx(
            file.as_raw_handle(),
            FileAttributeTagInfo,
            (&mut attributes as *mut FILE_ATTRIBUTE_TAG_INFO).cast(),
            std::mem::size_of::<FILE_ATTRIBUTE_TAG_INFO>() as u32,
        )
    };
    if succeeded == 0 {
        return Err(io::Error::last_os_error());
    }
    if !is_socket_tag(attributes.FileAttributes, attributes.ReparseTag) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Refusing to remove a path that is not a Windows AF_UNIX socket",
        ));
    }
    let mut identity = FILE_ID_INFO::default();
    // SAFETY: a valid owned handle and a correctly sized, writable native
    // FILE_ID_INFO buffer are supplied for FileIdInfo. Unsupported filesystems
    // fail closed; there is no pathname-only fallback.
    let succeeded = unsafe {
        GetFileInformationByHandleEx(
            file.as_raw_handle(),
            FileIdInfo,
            (&mut identity as *mut FILE_ID_INFO).cast(),
            std::mem::size_of::<FILE_ID_INFO>() as u32,
        )
    };
    if succeeded == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(SocketIdentity {
        volume_serial: identity.VolumeSerialNumber,
        file_id: identity.FileId.Identifier,
    })
}

fn is_socket_tag(attributes: u32, reparse_tag: u32) -> bool {
    attributes & FILE_ATTRIBUTE_REPARSE_POINT != 0
        && attributes & FILE_ATTRIBUTE_DIRECTORY == 0
        && reparse_tag == IO_REPARSE_TAG_AF_UNIX
}

#[cfg(test)]
mod tests {
    use super::*;

    // These are pure classification tests. Running on Windows is still required
    // to verify native handle opening, live listeners, stale paths, and cleanup.
    #[test]
    fn accepts_only_non_directory_af_unix_reparse_points() {
        assert!(is_socket_tag(
            FILE_ATTRIBUTE_REPARSE_POINT,
            IO_REPARSE_TAG_AF_UNIX
        ));
        assert!(!is_socket_tag(0, IO_REPARSE_TAG_AF_UNIX));
        assert!(!is_socket_tag(FILE_ATTRIBUTE_REPARSE_POINT, 0xa000_000c));
        assert!(!is_socket_tag(FILE_ATTRIBUTE_REPARSE_POINT, 0xa000_0003));
        assert!(!is_socket_tag(
            FILE_ATTRIBUTE_REPARSE_POINT | FILE_ATTRIBUTE_DIRECTORY,
            IO_REPARSE_TAG_AF_UNIX
        ));
    }

    #[test]
    fn identity_requires_both_volume_and_full_file_id() {
        let original = SocketIdentity {
            volume_serial: 1,
            file_id: [2; 16],
        };
        assert_ne!(
            original,
            SocketIdentity {
                volume_serial: 2,
                ..original
            }
        );
        assert_ne!(
            original,
            SocketIdentity {
                file_id: [3; 16],
                ..original
            }
        );
    }
}

"""Inspect and drive only the owned QA app's Windows common file dialog."""
import ctypes
import json
import sys
from ctypes import wintypes as W

pid = int(sys.argv[1])
user = ctypes.WinDLL("user32", use_last_error=True)
CALLBACK = ctypes.WINFUNCTYPE(W.BOOL, W.HWND, W.LPARAM)
user.GetWindowTextW.argtypes = [W.HWND, W.LPWSTR, ctypes.c_int]
user.GetClassNameW.argtypes = [W.HWND, W.LPWSTR, ctypes.c_int]
user.GetWindowThreadProcessId.argtypes = [W.HWND, ctypes.POINTER(W.DWORD)]
user.GetDlgCtrlID.argtypes = [W.HWND]
user.SendMessageW.argtypes = [W.HWND, W.UINT, W.WPARAM, W.LPARAM]
user.SendMessageW.restype = W.LPARAM

def info(hwnd):
    title = ctypes.create_unicode_buffer(1024)
    kind = ctypes.create_unicode_buffer(256)
    user.GetWindowTextW(hwnd, title, len(title))
    user.GetClassNameW(hwnd, kind, len(kind))
    return {"handle": int(hwnd), "class": kind.value, "id": user.GetDlgCtrlID(hwnd), "text": title.value}

dialogs = []
@CALLBACK
def window(hwnd, _):
    owner = W.DWORD()
    user.GetWindowThreadProcessId(hwnd, ctypes.byref(owner))
    if owner.value == pid and info(hwnd)["class"] == "#32770":
        dialogs.append(hwnd)
    return True
user.EnumWindows(window, 0)
if len(dialogs) != 1:
    raise SystemExit(f"Expected one common dialog in owned pid {pid}, found {len(dialogs)}")
dialog = dialogs[0]
children = []
@CALLBACK
def child(hwnd, _):
    children.append(info(hwnd))
    return True
user.EnumChildWindows(dialog, child, 0)
if len(sys.argv) == 2:
    print(json.dumps({"dialog": info(dialog), "controls": [c for c in children if c["class"] in ("Edit", "Button", "ComboBox", "ComboBoxEx32")]}, ensure_ascii=False))
else:
    edits = [c for c in children if c["class"] == "Edit" and c["id"] in (1001, 1148)]
    buttons = [c for c in children if c["class"] == "Button" and c["id"] == 1]
    if len(edits) != 1 or len(buttons) != 1:
        raise SystemExit("File-name Edit 1001/1148 / confirm Button 1 is ambiguous")
    value = ctypes.create_unicode_buffer(sys.argv[2])
    user.SendMessageW(edits[0]["handle"], 0x000C, 0, ctypes.cast(value, ctypes.c_void_p).value)
    readback = ctypes.create_unicode_buffer(32768)
    user.SendMessageW(edits[0]["handle"], 0x000D, len(readback), ctypes.cast(readback, ctypes.c_void_p).value)
    actual = readback.value
    if actual != sys.argv[2]:
        raise SystemExit("Native file-name readback did not match")
    user.SendMessageW(buttons[0]["handle"], 0x00F5, 0, 0)
    print(json.dumps({"selectedPath": actual, "ownedPid": pid}, ensure_ascii=False))

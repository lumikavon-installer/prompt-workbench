# Dependencies and notices

The source uses Rust crates locked in Cargo.lock and JavaScript packages locked in package-lock.json and ui/package-lock.json. Do not replace the lockfiles in a reproducible build without reviewing updates.

Principal packages:
- Tauri / tauri-plugin-dialog: MIT OR Apache-2.0
- React, TypeScript, Vite, Vitest, lucide-react: MIT
- SQLite: public domain; rusqlite: MIT
- serde / serde_json, reqwest, keyring, uuid, tempfile: permissive MIT/Apache/BSD combinations; consult each resolved package's license.
- uds_windows: MIT OR Apache-2.0
- image: MIT OR Apache-2.0

No downloaded commercial fonts or stock imagery. The app icon is generated for this project. No real prompt corpus, API credentials or model outputs are distributed. Test strings are synthetic fixtures, never runtime demo state.

Model service usage and generated outputs are subject to the user's chosen provider's terms; the project does not grant access to paid APIs. For redistributed binary packages, include license texts for all bundled dependencies and platform runtimes. The build source itself does not install Windows/Linux system components or accept their agreements automatically.

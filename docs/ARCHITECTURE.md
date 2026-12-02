# Architecture

React/TypeScript UI → Tauri `rpc(method, params)` → shared App → SQLite domain / optional provider adapter.
Skill → promptctl → AF_UNIX file → bounded v1 protocol → the same App.

- core: schema/CRUD/search/categories/history/variables/local optimizer/backup transactions.
- provider: shared `~/.config/ai.yml` endpoint/key/model, SQLite-backed non-AI preferences, bounded synchronous HTTP in worker threads, typed validation and explicit consent. Public IPC never returns the key.
- transport: directory checks, service lock, AF_UNIX listener/client, strict envelopes, framing and resource bounds.
- cli: independent client commands and standalone service host. Never opens the database for client calls.
- src-tauri: frameless window lifecycle, localized tray, single instance, global shortcut, autostart reconciliation and background `spawn_blocking`; network/storage do not execute on the UI thread. Close hides; tray Exit asks the UI to guard unsaved edits.
- ui: actual desktop adapter, typed Chinese/English dictionary, local view/editor state, custom titlebar, no browser demo success path.

SQLite is authoritative for structured prompt data and application preferences, with transactional revision/version updates. A backup is a versioned prompt/history JSON snapshot; API keys are never part of it. AI credentials are plaintext in the user's explicitly selected shared YAML configuration, not an OS keyring. Preserve unrelated YAML fields; invalid YAML must not be overwritten. No analytics or mandatory external services.

AF_UNIX on Unix uses a 0700 user-owned directory and 0600 socket. Windows uses native AF_UNIX (`uds_windows`), not a named-pipe or TCP substitution, within the current user's local profile directory. Privileged administrators and processes under the same OS identity are inside the trust boundary. Windows ACL/native socket behavior still requires target-system testing.

References: https://docs.rs/uds_windows/1.2.1/uds_windows/ ; https://v2.tauri.app/ ; https://www.sqlite.org/transactional.html

Windows socket cleanup validates IO_REPARSE_TAG_AF_UNIX and volume/file identity using a no-follow handle; deletion targets that validated handle. Unsupported filesystem/API or sharing errors fail closed and preserve the path. Unix verifies socket type and identity. These Windows handle operations have compiled but need native verification. Windows data directory ACLs are inherited, not explicitly hardened; use the current user's private profile, never a shared/custom public directory. Native backup commands trust the local main-window frontend and same OS user; picker selection is not a cryptographic file grant.

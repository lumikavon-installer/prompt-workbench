# Independent acceptance review

Scope: review against `PRODUCT.md` and `STORIES.md`, executable Rust acceptance tests in `tests/qa`, CLI validation before transport, and source-level UI/transport/provider inspection. This is not native desktop or live network certification.

## Reproduce

From repository root, use a Rust toolchain and run:

```sh
cargo test --manifest-path tests/qa/Cargo.toml --offline
cargo test -p prompt-core -p prompt-provider -p prompt-transport --offline
cargo build -p promptctl --offline
python3 tests/qa/cli_parse.py
```

This environment used `CARGO_HOME=../.container-tools/cargo`, `RUSTUP_HOME=../.container-tools/rustup`, and that Cargo bin directory in PATH. Independent package has its own lockfile and workspace so it does not change product workspace membership. Set `CARGO_TARGET_DIR=$PWD/target` to reuse compiled dependencies.

No test here starts a socket server or calls a valid socket client request. AF_UNIX had previously been explicitly denied by this execution environment (`PermissionError(1, Operation not permitted)`); the denial was respected, not retried or circumvented. No desktop GUI, external model endpoint, or credential write was attempted.

## Acceptance matrix

| Story | Executable evidence | What remains unverified |
| --- | --- | --- |
| S01 local persistence | Empty database; reopen after two independent database connections; future schema rejected without downgrade | Native installation/startup, macOS/Windows filesystem/keyring integration |
| S02 CRUD/search | Independent copy, archive/restore, exact tag filter, full-text query, nonoverlapping pages, invalid update rollback, stale archive/delete denial | Large-library responsiveness, actual UI accessibility of every page |
| S03 variables/versions | Unicode replacement, nonrecursive substitution, missing values, invalid variable types, malformed template rejection, restore adds history, cross-prompt restore rejected, simultaneous writes admit one revision winner | Native editor interactions and IME behavior |
| S04 optimization | Local application; stale candidate rejection; undo blocked after unrelated edits; variable-count/constraint validation | Semantic quality of model rewrite; remote workflow UI after repairs |
| S05 debug/provider | Local debug survives backup roundtrip; explicit consent rejected before external action; provider unit tests cover invalid/empty outputs, constraints, image decoding, safe URLs, settings | Live timeout/rate-limit responses, actual billing behavior, OS credential persistence, live image/text generation |
| S06 socket/CLI | Pure frame boundaries, incomplete frame, invalid UTF-8/JSON, unknown fields, invalid IDs/method/version/params; eight CLI validation cases before any connection | All actual IPC: permissions at bind, service locking/races, trickle-timeout behavior, two processes, Windows AF_UNIX, crash recovery |
| S07 desktop | Source inspection found and reported selection/revision, remote history, optimization undo, variable form, pagination and close-guard issues | Real Tauri GUI, visual QA, responsive behavior, keyboard/focus/close behavior; jsdom tests are separate and not native acceptance |
| S08 backup/Skill | Invalid backup atomicity, prompt/version/debug recovery, collision IDs remap associated history, invalid history reference rollback | Native save/download interaction, full CLI Skill end-to-end against running service; transient candidate/undo state is not included in backup |
| S09 delivery | Independent package compiles and CLI binary builds; raw execution logs retained | Target-OS build/package/install/signing and GUI smoke tests; lead owns final fmt/clippy/build status |

## Defects found and regression coverage

- List selection called `prompts.touch`, which incremented revision and made first editor save stale. Core changed touch to independent last-used metadata. Regression proves unchanged revision/history and successful subsequent save.
- Backup originally omitted versions/debug history. Core now preserves both and remaps related references on collision. Independent fresh-import and same-database merge tests pass.
- Malformed nested braces could require a hidden variable absent from the form. Core now rejects malformed templates with `invalid_template`. Regression passes.
- Duplicate of a maximum-length title appended a suffix beyond the validation limit. Core now truncates the suffix safely and validates saved records; independent regression passes.
- Source review also reported UI remote debug not persisted, remote optimization bypassing undo, inconsistent Unicode variable parsing, omitted archive/delete revisions, silent list truncation, and provider settings corruption blocking offline startup. Owners repaired these; source inspection alone is not a pass. The independent App test confirms corrupt provider settings preserve the original file and leave offline prompt creation working. Six mocked UI tests pass; actual desktop behavior remains unverified.
- Transport source review reported per-read timeouts allowing indefinite slow trickle, blind socket cleanup, detached workers across shutdown, and incomplete response envelope validation. Lead owns fixes and pure tests; real socket lifecycle remains unverified.

## Results and interpretation

Raw logs under `tests/qa`: `initial-run.log`, `latest-run.log`, `cli-build.log`, `cli-run.log`, `component-run.log`, `ui-run.log`. Initial independent run had 14/15 passes and caught malformed-brace behavior. After parser changes, 15/15 passed. Expanded suite initially had 20/21 passes and caught maximum-length duplicate titles. Eight CLI parser/error cases passed. The final appended result below supersedes these intermediate counts.

A green pure suite proves the listed logical assertions only. It does not establish native UI success, real IPC interoperability, model availability, or credential-store behavior. Development time is actual elapsed work, not multiplied by parallel workers, and no six-hour completion claim is made.

### Final independent run (2026-10-17 UTC)

- 22 independent Rust acceptance tests passed, 0 failed, 0 ignored. `latest-run.log` is the final successful run.
- Eight CLI pre-transport parser/error cases passed; CLI build passed.
- Six React/jsdom UI tests passed on independent rerun. They mock Tauri invoke and native-window handlers and therefore do not test real desktop integration.
- Earlier component run passed core 20, provider 16, transport 3; those counts are a snapshot and are not claims about later owner-added tests.
- The corrupt-provider App test first exposed a fixture directory mode mismatch. After explicitly creating the fixture with private 0700 permissions on Unix, offline creation passed. This was an expected security rejection, not a product failure.
- Additional UI review found local-history rerun reading the wrong variable field and remote rerun using rendered text where the backend requires current saved template text. Findings were sent to the UI owner; no historical-model rerun is certified by this report.

### Additional adversarial acceptance pass

Seven further independent tests cover:

- Native file helper APIs directly, without socket transport: absolute-path enforcement, a new export file, existing-file no-clobber, successful fresh-library import, directory rejection, malformed JSON/schema atomicity, and unchanged source file bytes.
- Backup separation from neighboring provider settings using a synthetic secret canary. No real credential or keyring write is used.
- The full App dispatch boundary: invalid/stale provider calls and denied consent leave the saved prompt unchanged; registering a candidate does not apply it; explicit apply/undo works.
- A deterministic template corpus: 56 combinations of Unicode/emoji/combining-script names and literal values, eight malformed templates, and oversized substitution expansion. This is bounded corpus testing, not a claim of exhaustive fuzzing.
- A malformed JSON request corpus through the real protocol executor with database emptiness checked after each rejected request.
- Imported timestamps with differing RFC3339 timezone offsets, checked for true chronological ordering rather than string ordering.

The first deeper run passed 28/29 and reproduced incorrect timezone ordering: `2026-01-01T01:00:00+02:00` sorted ahead of the later instant `2026-01-01T00:00:00Z`. The core owner added canonical UTC timestamps. A separate source finding identified import of nonregular paths as a possible blocking-read hazard; the transport owner added regular-file checks and Unix nonblocking/no-follow opening. The suite does not open FIFOs or devices.

Latest UI rerun source now uses the current saved template plus stored variables/parameters, including `input.variables` for local previews. This correctly matches the App provider boundary; it is explicitly a current-template rerun rather than an exact replay of historical text. UI owner added dedicated mocked regression tests. Version-list assertions were updated to retrieve full snapshots with `versions.get`, since history lists now return bounded summaries.

For repeat builds on constrained machines, standalone QA profile disables debug info and incremental compilation. The explicit equivalent is `CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0`.

### Final deeper run (supersedes earlier counts)

`tests/qa/deeper-run.log`: 29/29 independent Rust tests passed, 0 failed, 0 ignored, including the timezone-offset regression after canonicalization and all file helper checks. `deeper-initial-run.log` preserves the earlier reproduced timestamp failure.

`tests/qa/ui-run.log`: 19/19 React/jsdom tests passed on independent rerun, including both local and provider history rerun parameter assertions. These remain mocked integration tests, not a native WebView or OS-window test.

No socket, real model request, OS-keyring write, or native GUI action was performed in either acceptance pass. All new file I/O used temporary fixture directories. The synthetic secret canary never entered a real credential store.

### Final desktop and CLI boundary source review

Reviewed Tauri command routing, generated capability manifests, CSP, backup dialogs/helpers, CLI input loading, runtime NDJSON framing, and explicit logging sites without launching a desktop or socket.

Source-confirmed protections:

- Only the local main window has capabilities. The final permission list is limited to event listen/unlisten, window destruction for the close guard, and open/save dialogs. Broad `core:default` access was removed after review.
- CSP permits bundled scripts, IPC connections, and local/data/blob images, blocks frames/objects, and now includes `form-action 'none'`. No raw HTML rendering, eval, or dynamic JavaScript construction was found in UI source.
- Native backup file commands are handled by desktop routing and are not exposed by socket dispatch. Export requires an absolute filename and never replaces an existing file. Import requires an absolute regular file, has a 50 MiB read bound, and on Unix uses no-follow/nonblocking open plus post-open file-type verification. CLI JSON file loading was hardened the same way after review.
- Runtime request reading uses an absolute deadline and bounded buffered reads. Responses are bounded and their protocol version, correlation ID, success/error, and result presence are checked. This is source review, not runtime IPC validation.
- Provider errors do not include upstream response bodies or raw credential values; provider settings return only key-presence state. CLI intentionally prints requested domain results, which can contain prompt text. No prompt/key logging statement was found. Argument-parser errors may echo invalid argument values; do not supply secrets as arbitrary command-line options or interpret this as universal output redaction.

The trusted boundary is the local frontend and same OS user. A selected backup path is not a cryptographically enforced picker grant, and same-user processes can invoke the local API. Windows filesystem isolation relies on inherited/user-chosen directory ACLs rather than the Unix owner/mode checks; native Windows isolation remains unverified. The final Windows helper opens the final path component without following reparse points, requires the AF_UNIX reparse tag, records volume/file identity, and deletes through the validated handle. Shutdown cleanup requires the captured identity; unexpected types or identity changes fail closed. Trusted/access-controlled parent directories remain required. Source and cross-compilation review do not prove native Windows behavior.

A further malformed-backup finding was reported: imported debug result/error fields could contain wrong primitive types (for example `result.images={}` or an object-valued `text`) and crash history rendering. A pure atomic-import regression was added under `malformed_imported_debug_shapes_are_atomic`; do not count it as passing until the subsequent execution log confirms it. Owners are adding importer validation and defensive UI rendering.


### Final boundary regression result

`tests/qa/final-boundary-run.log`: 30/30 independent Rust tests passed. The new malformed-history regression validates a legitimate provider-image fixture first, then rejects nine corruptions atomically while comparing all preexisting prompt/category/version/debug data. `tests/qa/ui-run.log`: 25/25 mocked UI tests passed on independent rerun, including malformed imported history and image-source guards.

Core now validates durable debug shapes before save/import and performs bounded raster decoding for imported base64 images. UI additionally guards primitive types and image sources before displaying them. Core source now applies a 16 MiB list materialization budget and 40 MiB backup preflight; native export writes compact JSON and rejects a final file above the supported 50 MiB restore limit before publishing it. These source checks address the earlier unbounded-result warning; exhaustive peak-memory/load testing was not performed.

The Windows safe-path helper supersedes the intermediate blanket `STALE_SOCKET_PATH` fallback discussed during review. Real Windows filesystem/socket behavior and ACL isolation still require native testing. No denied operation was retried, and no socket or GUI was launched for this review.

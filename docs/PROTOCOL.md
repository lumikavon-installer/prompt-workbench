# Local protocol v1

Transport: a true AF_UNIX stream socket file `prompt.sock` under the data directory. There is no TCP port. One UTF-8 JSON object plus newline per connection; one response then close. Request maximum 1 MiB; response maximum 32 MiB, at most four simultaneous client workers. Server gives ten seconds total to receive a complete request, not ten seconds per byte. CLI response timeout defaults 30 seconds, configurable 1–600. Online provider jobs may require a longer client timeout; a timeout does not prove the operation was canceled. Never automatically repeat a timed-out mutation.

Request:
```json
{"version":1,"id":"unique-client-id","method":"prompts.list","params":{"query":"writing","limit":50,"offset":0}}
```
Success:
```json
{"version":1,"id":"unique-client-id","ok":true,"result":{"items":[],"total":0}}
```
Failure:
```json
{"version":1,"id":"unique-client-id","ok":false,"error":{"code":"PROTOCOL_VERSION","message":"Supported protocol major version: 1"}}
```
Unknown envelope fields, invalid IDs/methods, nonobject params, malformed UTF-8/JSON and unsupported major versions are rejected. Additive result fields may appear in minor releases; clients should ignore them. A major version mismatch is a hard failure. Domain error codes are lower-case (`validation`, `conflict`, `not_found`); transport/provider codes are uppercase. Clients must branch on code rather than parse messages. Prompt bodies and keys are not logged.

## Methods

- prompts.list: query/title (exact)/category/scene/tag/favorite/archived, limit and offset; returns items,total.
- prompts.get: id. prompts.create: title,body plus description/category/scene/tags/favorite.
- prompts.update: id,revision and changed fields. Stale revisions fail atomically.
- prompts.archive/restore/delete: id and revision. prompts.duplicate: id.
- `prompts.delete_many` accepts `items`, an array of 1 to 4,000 `{id,revision}` objects with unique IDs. It deletes the entire batch in one transaction and returns `{deleted:number}`. Invalid, missing, or stale entries leave the batch intact.
- `prompts.reorder` accepts `{id,target_id,position}`. Use `before` or `after` for `position`. It returns `{moved:boolean}` and changes the global order used by `prompts.list` with `sort:"manual"`. Filters and pagination apply to that order.
- prompts.touch: id; records recent use without modifying document revision.
- categories.list/create/rename/delete: name/new_name; deleting a category retains prompts as unclassified.
- `categories.reorder` accepts `{name,target,position}` and returns `{moved:boolean}`. Use `before` or `after` for `position`. `categories.list` returns `{items:string[]}` in persisted order.
- versions.list: id,limit,offset; versions.get: id,version_id for full snapshot. versions.restore: id,version_id,revision; creates a new current revision.
- render: id or body, variables object; returns text,variables,missing.
- debug.run: id,variables; persists a local template preview, never claims a model ran.
- debug.list: id,limit,offset returns summaries and total; debug.get: id reads a complete run by its run ID.
- optimize: id or body; local conservative normalization candidate, explicitly rule_based.
- optimization.apply: id,revision,optimization_id; optimization.undo: id,revision.
- provider.get/set: configuration and optional write-only apiKey; provider.check requires consent:true.
- provider.test: read-only unsaved form test. Required baseUrl,model,consent:true; optional apiKey,clearApiKey,timeoutMs,maxRetries. Sends a short text completion; returns ok,model,elapsedMs only. No settings/history persistence. Blank keys can reuse a saved key only for an exactly normalized matching URL; a changed URL without an explicit new key fails NEW_KEY_REQUIRED. clearApiKey does not delete the saved key during testing. UI confirmation displays the same frozen target snapshot used by this request.
- provider.debug/optimize: id,revision,prompt (matching saved body),kind text/image,variables,consent:true; optional validated parameters or protected constraints. Runs are persisted and optimization candidates must be applied separately.
- `provider.create_prompt` takes `requirements` (nonblank UTF-8, up to 16 KiB) and `consent: true`. It sends the requirements and a bounded list of category names to the configured text provider and returns the persisted prompt. A new category is saved in the same transaction.
- backup.export/import: versioned JSON snapshot; import takes data and mode:merge. No secret keys included. Large exports that exceed response limit fail clearly; desktop can export larger backups.
- prompts.list also accepts `search_fields:"title_description"` for literal, case-insensitive ASCII / Chinese substring matching on name and description (whitespace-separated terms must all match). `include_archived:true` searches both active and archived prompts. Existing full-text `query` behavior is preserved when `search_fields` is omitted. Filtering, pagination and response byte limits still apply.
- system.info: protocol, storage and socket paths. `socket.status/start/stop` are desktop lifecycle commands, not remote control RPC.
- settings.get/set: SQLite-backed locale (`zh-CN` / `en`), globalShortcut, autoStart, silentStart, imageModel, timeoutMs, maxRetries. Set is a validated partial update. It never accepts API keys or endpoint/model fields. Socket clients changing desktop preferences must restart the desktop to apply OS-side effects; desktop UI uses the coordinator below.
- Desktop-only `desktop.get/set`: preference/runtime coordinator for global shortcut, tray locale/title and autostart. Set accepts only locale/globalShortcut/autoStart/silentStart and reports registration/OS failures without silently claiming persistence. `preferences-changed` publishes committed preferences and runtime diagnostics. `exit-requested` asks the frontend to guard unsaved edits; `desktop.exit` then stops the app. Window close hides rather than exits.

Provider Base URL/API Key/text model use `~/.config/ai.yml` (`ai.openai.base_url/api_key/model`, or an existing flat mapping). `provider.get` returns key presence only. `provider.set` never accepts arbitrary file paths and refuses to carry an existing key to a changed endpoint without a replacement key or explicit clear. Invalid YAML is not overwritten. AI credentials do not enter SQLite or prompt backups; the YAML file itself is plaintext and must be protected by the user's OS account. Non-AI provider preferences are persisted transactionally in SQLite.

## Failure/recovery

`SERVICE_UNAVAILABLE`: start desktop or standalone service. `ALREADY_RUNNING`: existing instance owns service lock. `UNSAFE_PATH/PERMISSIONS`: do not chmod random directories; select/create a dedicated private app directory. `TIMEOUT`: inspect state before repeating writes. `CONFLICT`: re-read current revision. `FRAME_TOO_LARGE/RESPONSE_TOO_LARGE`: narrow data. `PROVIDER_NOT_CONFIGURED`: save configuration in desktop. `CONSENT_REQUIRED`: no remote request occurred. `PROVIDER_TIMEOUT`: provider may have processed the request; manual retry only.

Server socket stop prevents new clients. Already accepted bounded operations may finish; their lock remains held until completion, so immediate restart can report ALREADY_RUNNING. An OS crash releases the file lock. Next start removes only a stale socket under the locked private directory, never an arbitrary regular file. Same-user local processes are trusted; this is not a multi-tenant remote API.

Windows socket cleanup validates IO_REPARSE_TAG_AF_UNIX and volume/file identity using a no-follow handle; deletion targets that validated handle. Unsupported filesystem/API or sharing errors fail closed and preserve the path. Unix verifies socket type and identity. These Windows handle operations have compiled but need native verification. Windows data directory ACLs are inherited, not explicitly hardened; use the current user's private profile, never a shared/custom public directory. Native backup commands trust the local main-window frontend and same OS user; picker selection is not a cryptographic file grant.

# 提示词 · prompt

本地优先的个人提示词管理桌面应用。Rust/SQLite 共享业务层，React + TypeScript 界面，Tauri 2 桌面壳，独立 prompt-cli 与 Skill 通过真实 Unix Domain Socket 通信。桌面端使用 Monaco 编辑与展示提示词正文，支持分类、版本历史和本地备份；正文栏可调用文本模型优化当前草稿，模板调试通过 CLI / Skill 使用。

## 环境

- Rust stable（开发记录使用 1.99.1）、Node.js 22+、npm。
- Windows 10 1803+ / Windows 11：MSVC C++ Build Tools、WebView2；AF_UNIX 是操作系统依赖。
- Linux：Tauri 2 所需 WebKitGTK 4.1、GTK3、OpenSSL 构建工具；托盘还需要桌面环境支持的 AppIndicator。
- macOS：Xcode command-line tools。
- 具体测试状态见 docs/TESTING.md。源码存在、交叉编译与真实桌面验收是不同阶段。

## 开发 / 构建 / 测试

```bash
npm ci
npm --prefix ui ci
npm run dev
npm run build
cargo build --locked --release -p promptctl
cargo test --locked --workspace --exclude prompt-workbench
cargo clippy --locked --workspace --exclude prompt-workbench --all-targets -- -D warnings
npm --prefix ui test
npm --prefix ui run build
```

完整检查脚本：Linux/macOS 使用 `bash scripts/check.sh`，Windows PowerShell 使用 `./scripts/check.ps1`。真实 Socket 测试需另外显式运行下方验收命令，默认测试不会将其误计为通过。

Windows 原生冒烟（先从托盘退出运行中的应用）：`./scripts/smoke-desktop.ps1`、`./scripts/smoke-single-instance.ps1`。升级功能、验证范围与未覆盖项见 [docs/DESKTOP-UPDATE.md](docs/DESKTOP-UPDATE.md)。

`npm run build` 通过 Tauri 生成目标平台安装包，需在对应系统与完整依赖环境运行。前端可单独启动以调试布局，但没有 Tauri 时明确显示桌面服务不可用，不提供虚构数据库。

Windows NSIS 安装包以管理员权限安装，并将 `prompt-cli.exe` 安装到 System32；若该位置已有不属于本安装的同名文件，安装会中止。Linux Debian 包将 `prompt-cli` 安装到 `/usr/local/bin`。打包前会构建 CLI；独立构建后的可执行文件位于 `target/release/prompt-cli`（Windows 带 `.exe`）。

## 桌面窗口与常驻

- 无系统标题栏；顶栏空白区域可拖动、双击最大化，右侧提供最小化、最大化/还原、关闭按钮。
- “关闭到托盘”默认开启，关闭窗口时隐藏并保留编辑内容；可在桌面偏好中关闭该选项，关闭窗口时退出，未保存修改需先确认。托盘菜单可显示、隐藏和彻底退出。
- 默认全局快捷键 **Alt+Shift+P**，可在设置修改；用于隐藏或唤出窗口，最小化后也可恢复。占用冲突会明确报错。
- 应用内 **Ctrl+N** 新建提示词（未保存编辑会先确认），**Ctrl+P** 打开全局快速搜索，按名称和描述进行部分匹配，覆盖全部分类及归档提示词，不受列表筛选影响。支持 ↑/↓ 选择、Enter 复制正文、Ctrl+Enter 打开、Esc 关闭。复制结果在右下角显示 3 秒，复制不影响当前草稿；打开其他提示词前保留草稿确认。macOS 也支持对应 Command 快捷键；正文编辑器内同样有效。
- 通过侧栏的「智能创建」输入需求。点击「生成并保存」后，工作台将需求和可用分类名称发送给已配置的文本模型，生成正文、标题、描述、分类、场景和标签，并自动保存到本地。
- 设置提供中文 / English 切换，界面即时生效，选择保存在 SQLite；用户提示词内容不会被翻译。
- 设置分为桌面偏好、模型服务、备份与迁移、本地服务四组 Tab，切换保留草稿。桌面偏好首先显示开机启动、静默启动和关闭到托盘。模型服务的“测试连接”点击后直接使用当前表单执行，不自动保存配置。
- 窗口大小、位置和最大化状态在退出后还原；列表和网格视图可切换并记住上次选择。
- 分类和提示词项提供自定义右键菜单，替代浏览器菜单；删除保留确认，菜单支持方向键、Enter、Escape 和 Shift+F10。详见 [设置与菜单升级记录](docs/SETTINGS-MENUS-UPDATE.md)。
- 提示词列表支持多选和批量删除。确认前可查看待删除数量。
- 拖动侧栏分类或手动排序视图中的提示词可调整顺序，顺序保存在本地数据库。列表也可按更新时间查看，「最近使用」按使用时间排列。
- 开机启动和静默启动为两个独立开关，默认均关闭。静默启动不显示主窗口，可通过托盘或快捷键唤出；也可使用 `prompt-workbench.exe --silent` 单次静默启动。
- 应用为单实例；再次启动会唤出已运行的窗口。彻底退出请使用托盘菜单。
- 正文使用本地打包的 Monaco Editor，支持 Markdown 高亮、行号、自动换行、查找替换及 Ctrl/Cmd+S 保存；历史正文以只读编辑器展示。
- 提示词工作区仅保留“编辑提示词”和“版本与记录”；已有调试记录可查看。设置中的模型服务仅配置文本模型。
- 正文栏的“优化提示词”点击后直接使用已配置的文本模型优化当前草稿，不再显示执行前确认和费用勾选。生成结果预览后采纳，点击“保存修改”才写入本地。生成期间新增的编辑不会被覆盖。
- `npm run dev` 的桌面标题栏提供“切换开发者工具”按钮，可打开或关闭 Chrome DevTools；发布版不包含此按钮与后端控制入口。

## 存储与隐私

默认目录由 directories 的 ProjectDirs 决定：Linux 为 `$XDG_DATA_HOME/promptworkbench`（通常 `~/.local/share/promptworkbench`）；Windows 为 `%LOCALAPPDATA%\PromptWorkbench\PromptWorkbench\data`；macOS 为 `~/Library/Application Support/local.PromptWorkbench.PromptWorkbench`。实际路径以设置 / `prompt-cli info` 为准。可用 `PROMPT_WORKBENCH_DATA_DIR` 指定专用目录，桌面与 CLI 必须一致。

应用数据目录包含 prompts.sqlite3 及 SQLite WAL/SHM、service.lock、prompt.sock。语言、全局快捷键、开机启动、静默启动、图像模型、超时与重试等配置存入 SQLite。AI 的 Base URL、API Key、文本模型单独读写 `~/.config/ai.yml`（Windows 为 `%USERPROFILE%\.config\ai.yml`），兼容已有 `ai.openai` 嵌套或扁平三字段结构，保留无关配置字段。密钥为本地 YAML 明文，不再写系统凭据库，界面只显示是否存在、不回显密钥。请保护用户目录与磁盘；不要提交或分享此文件。无遥测、无默认云同步。

现有配置示例（请勿将真实密钥提交到源码）：

```yaml
ai:
  openai:
    base_url: https://api.openai.com/v1
    api_key: YOUR_API_KEY
    model: gpt-4o-mini
```

保存会保留无关 YAML 字段的值，但会重新规范化格式，不保留注释。Unix 新写入文件权限为 0600，Windows 文件继承配置目录 ACL。单文件原子替换与失败回滚不等同于 YAML、SQLite 跨文件的断电原子事务。旧 `provider-settings.json` 仅首次迁移有效的非 AI 设置，旧文件原样保留；已有 SQLite 设置优先。Unix 数据目录仍要求当前用户拥有且 mode 0700，Socket mode 0600；Windows 请使用当前用户的私有目录，不要复用共享目录。

界面备份导出为版本化 JSON，包含提示词与历史；应妥善保管。导入采用非破坏合并，ID 冲突创建副本，不覆盖已有记录。复制备份数据库时先退出应用；不要单独复制活动 WAL 数据库主文件。未来格式和损坏数据库会被拒绝，不自动重建覆盖用户数据。

## CLI / Skill

桌面启动即尝试启动 Socket 服务。或者独立运行：
```bash
prompt-cli serve
prompt-cli info
prompt-cli search 写作 --scene text --limit 50
prompt-cli get PROMPT_ID
prompt-cli create new-prompt.json
prompt-cli update update.json
prompt-cli render PROMPT_ID --variables values.json
prompt-cli optimize PROMPT_ID
prompt-cli archive PROMPT_ID --revision 1
```

将 skills/prompt-workbench 复制到支持 SKILL.md 的工具的 skills 目录，并确保 prompt-cli 位于 PATH。无需安装后台远程服务。完整格式见 docs/PROTOCOL.md 与 Skill 文档。

同一用户多个服务争抢时返回 ALREADY_RUNNING。服务停止/崩溃后客户端显示错误；下次请求可重连。超时不代表服务端 mutation 已取消，不自动重试写操作。

## 模型服务

在设置中读写 OpenAI-compatible Base URL、文本模型和 API Key，对应 `~/.config/ai.yml` 的 `ai.openai.base_url/api_key/model`。图像模型、超时及限流重试保存在 SQLite。HTTPS（本机 loopback 可 HTTP）、禁跟随重定向。桌面正文优化和连接测试由对应按钮直接发起；CLI 的远端操作仍需协议中的 consent 参数。模型能力/参数因服务商而异，返回明确错误。未配置或网络失败不影响本地管理。旧版本系统凭据库中的密钥不会自动复制到 YAML；需要时请在设置中重新填写。

应用偏好通过本地 socket 注册到 AI Config Manager，并在管理器稍后启动时重试注册。该桥同步可移植的应用偏好；保存共享 `ai.yml` 后会写入管理器使用的持久变更标记，管理器启用 AI 配置自动同步后会处理该变更，即使管理器稍后启动也可接收。标记写入失败时界面会提示；同步方向和冲突由管理器决定。管理器加密的密钥通过其本地鉴权接口读取，需要管理器运行；应用自行保存的新密钥仍为明文。

本地优化为保守换行规范化，不声称达到模型语义优化效果。远端优化保留占位符并校验指定原文约束，最终语义仍需用户审阅后采纳。历史和调试结果不自动变成执行指令。

## 故障处理

- SERVICE_UNAVAILABLE：启动桌面或独立服务，确认同一数据目录。
- PERMISSION_DENIED / EPERM：当前 OS/沙箱不允许 Socket；不要通过不安全网络替代。设置显示真实失败，仍可使用桌面内部业务。
- UNSAFE_PERMISSIONS：为应用选择专用、当前用户私有目录，勿降低其他目录保护。
- CONFLICT：另一个 UI/CLI 已更新，先重载再合并编辑。
- PROVIDER_NOT_CONFIGURED / INVALID_SETTINGS：检查 AI YAML 格式、模型名称和 API Key；不要把密钥放在命令行、日志或截图中。
- FRAME_TOO_LARGE：缩小单次请求；默认请求 1MiB、响应32MiB。
- GUI 构建失败：安装 Tauri 官方先决条件；见 https://v2.tauri.app/start/prerequisites/ 。

## 目录

crates/core（数据/模板/历史）、crates/provider（可替换模型）、crates/transport（AF_UNIX/协议）、crates/cli、src-tauri、ui、skills、docs、scripts、tests/qa。

### 支持环境中的真实 Socket 验收

以下命令会实际启动本地 AF_UNIX 服务，必须在允许此操作的目标系统运行。当前验证结果见 docs/TESTING.md；不要把默认 ignored 测试计作已通过：
```bash
cargo test --locked -p prompt-transport --test socket_runtime -- --ignored
python scripts/test_socket_cli.py --cli target/release/prompt-cli
```
Windows 将 CLI 路径改成 target/release/prompt-cli.exe。此脚本不调用远程模型，不改系统网络设置。

## 已知容量与安全边界

本工具是个人单用户库：单次提示词列表使用有界字节预算，过大时请降低分页大小。JSON 备份预检预算 40MiB，文件恢复上限 50MiB；超过容量时退出应用后备份完整 SQLite 文件及必要的 WAL/SHM，勿截断复制活动数据库。图像历史会校验格式和解码尺寸，界面更保守地只预览不超过4096×4096、8MiB base64 的 PNG/JPEG/WebP；外部图片链接不会自动加载。

Socket 与桌面 IPC 信任当前 OS 用户及本地前端，不提供多租户隔离。Windows 使用当前用户私有 profile 目录的继承 ACL；自定义共享目录不受支持。Windows Socket 清理验证 AF_UNIX reparse tag 和对象标识后通过句柄删除，未在真实 Windows 验证的行为仍列在测试记录。命令行错误可能回显错误参数，不要将密码、API Key 或敏感正文直接放在 shell 参数中；使用文件/标准输入和桌面凭据设置。

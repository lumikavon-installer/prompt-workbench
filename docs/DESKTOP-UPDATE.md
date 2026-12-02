# 桌面功能升级与验证

## 已实现

1. 移除系统标题栏；沿用原样式，在顶栏右侧提供最小化、最大化/还原、关闭按钮。空白处拖动、双击最大化。关闭隐藏到托盘，保留编辑状态。
2. 设置中即时切换简体中文 / English；内置界面、提示、对话框、标题和托盘菜单随语言更新，SQLite 记住选择。用户提示词、分类和标签不被翻译。
3. Base URL、API Key、文本模型使用 `~/.config/ai.yml`，兼容 `ai.openai.base_url/api_key/model` 和已有扁平三字段。其他偏好使用同一个 `prompts.sqlite3`，数据库迁移到 schema v4。
4. 启动创建托盘，提供显示、隐藏、退出；彻底退出前由前端保护未保存修改。无托盘时不会把静默窗口变成不可恢复的隐藏进程。
5. 默认全局快捷键 `Alt+Shift+P`，支持修改、冲突报错和失败回滚；可隐藏/唤出窗口、恢复最小化状态。再次启动唤出原实例。Windows 启动门禁补强插件的快速启动竞态。
6. 开机启动、静默启动两个独立开关，默认均关闭。`--silent` 单次静默，`--no-silent` 可覆盖已保存的静默偏好。

主要代码：`src-tauri/src/desktop.rs`、`single_instance.rs`、`ui/src/Titlebar.tsx`、`SettingsPanel.tsx`、`i18n.tsx`、`messages.ts`、`crates/core/src/settings.rs`、`crates/provider/src/config.rs`。

## 配置与安全边界

- API Key 为用户指定的本地 YAML **明文**，不再使用 OS 凭据库；公开 IPC 只返回是否存在，不回显密钥。提示词备份不包含 AI 配置或密钥。
- 每次获取配置和执行模型请求时重新读取 YAML；外部修改无需重启。保存保留无关字段的值，但不保留 YAML 注释与原排版。
- 空白密钥保留原值，显式清除才删除；变更目标地址时不自动把旧密钥带到新地址。
- 写入采用临时文件、同步、最终冲突检查和原子替换；Unix 权限 0600，Windows 继承用户配置目录 ACL。协作写入使用文件锁。不合作的外部编辑器仍存在极窄的比较到替换竞态，不能把它说成文件系统级原子 CAS。
- 返回失败时回滚 YAML/SQLite，含 SQLite COMMIT 失败的故障测试；不承诺跨文件断电原子性。
- 旧 JSON 只迁移有效的非 AI 配置且不覆盖已有 SQLite 设置，旧文件保持原样；旧 keyring 密钥不自动读取或复制。
- Socket 的 `settings.set` 只持久化；修改桌面相关偏好后需重启桌面应用才能更新 OS 注册。界面使用 `desktop.set` 协调 OS 效果、持久化、回滚和事件通知。

后续设置分组、右键菜单和当前表单模型测试的最新代码与验证结果见 [SETTINGS-MENUS-UPDATE.md](SETTINGS-MENUS-UPDATE.md)。下列原生窗口记录保留为此前升级的历史验收证据。

## 本机验证结果

环境：Windows x64 / MSVC，Node 24.12.0，Rust 1.92.0。以下为本次实际执行结果，不以模拟 IPC 冒充原生运行。

| 验证 | 结果 |
| --- | --- |
| `cargo fmt --all -- --check` | 通过 |
| `cargo clippy --locked --workspace --all-targets -- -D warnings` | 通过 |
| `cargo test --locked --workspace` | 72 项通过；2 项 opt-in Socket 测试默认 ignored |
| `cargo test --locked -p prompt-transport --test socket_runtime -- --ignored` | 2 项真实 Windows AF_UNIX 测试通过 |
| `cargo test --locked --manifest-path tests/qa/Cargo.toml --target-dir target` | 32 项独立测试 + 1 项 1500 条记录容量测试通过 |
| `npm --prefix ui test` | 4 个文件，45 项通过 |
| `npm run build` | TypeScript/Vite、原生 Release、MSI、NSIS 全部通过 |
| `./scripts/smoke-desktop.ps1` | 静默、无系统标题栏、真实全局快捷键显隐、最小化恢复、原生关闭隐藏、进程常驻、二次启动唤出均通过 |
| `./scripts/smoke-single-instance.ps1` | 8 次快速静默启动仅保留一个可响应、可见的实例 |

应用内快捷键增量：Ctrl+N 复用新建及未保存修改确认，Ctrl+P 聚焦并全选现有搜索关键词，不触发打印；支持 Command、忽略按键重复/额外修饰键/IME 组字，弹窗内不越过焦点限制。新增 8 项键盘回归测试；已重新生成原生可执行文件与两个安装包。本次未强制退出已有用户会话，正在运行的旧实例需从托盘退出后重新打开新版。

### 真实 WebView2 联调

使用临时数据库与本机 WebView2 CDP，未调用远端模型，未写真实 AI 配置：

- 设置中切换 English，重启后仍为英文。
- 设置保存 `silentStart=true` 后，不传命令行静默参数的下一次启动仍隐藏；已渲染页面后以 Win32 主窗口身份检查确认，再用默认快捷键唤出。
- 三个自定义窗口按钮均实际执行；最大化后按钮变为 Restore，恢复后变回 Maximize，没有 IPC 权限错误。
- 在编辑器输入未保存草稿，点击关闭到托盘；确认准确的原生主窗口已隐藏，再次启动唤出同一窗口，草稿仍在。
- 切换回中文后用户正文原样保留；页面错误和控制台错误均为空。
- 实际托盘 API 创建成功，快捷键注册无错误，开机启动的 OS 状态为关闭。

截图（均已核验文件存在）：

- `tests/qa/evidence/desktop-en.png`
- `tests/qa/evidence/desktop-zh.png`

自动化使用的数据库均为临时样例；测试脚本拒绝关闭已有用户会话，只清理自己启动的进程和临时数据。

### 未覆盖与限制

- 未实际注销/重启 Windows 来验证下一次登录的自动启动；未安装 MSI/NSIS 后再次执行安装验收。
- 未验证 macOS/Linux 的桌面、托盘和系统登录启动行为。
- 未执行真实付费模型请求，也未使用真实密钥做保存/清除测试。
- LSP 检查受本机工具链限制：`rust-analyzer.exe` 组件缺失。可运行 `rustup component add rust-analyzer`，或更新 `pi-lsp.json` 中的命令；本次使用 Rust 编译/Clippy 与 TypeScript 检查作为可执行诊断。

以上自动化范围通过，不代表所有平台和安装/系统登录场景已经完成产品发布验收。

## 构建产物

- `target/release/prompt-workbench.exe`
- `target/release/bundle/msi/Prompt Workbench_0.1.0_x64_en-US.msi`
- `target/release/bundle/nsis/Prompt Workbench_0.1.0_x64-setup.exe`

# 验证记录（开发中检查点）

## 当前桌面功能升级

本文件下方保留早期环境的历史检查点，不代表本机当前状态。本次无边框/中英文/配置迁移/常驻功能的验证记录见 `docs/DESKTOP-UPDATE.md`。真实 Windows AF_UNIX 的两项显式 ignored 测试已在本机执行并通过。

## 早期检查点（历史记录）

开始实际实现：2026-10-17 01:53 UTC。此记录为进行中检查点，不代表完成六小时要求或全部产品验收。

## 已执行

- 最终工作区 `cargo fmt --all -- --check`、`cargo clippy --locked --workspace --exclude prompt-workbench --all-targets -- -D warnings` 通过。
- Rust 核心 32 项测试：CRUD、筛选、版本/并发、变量、分页历史、备份恢复、坏/未来数据库保护、并发首次打开和时区归一化。
- Provider 17 项纯测试：配置、密钥字段隔离、模板和输出格式/图片解码、参数、错误处理。没有使用真实 API Key，没有访问外部模型。
- Transport 3 项纯协议测试：格式、版本、帧边界。真实 Socket 集成测试 2 项明确 ignored，不计通过。
- 独立 QA 30 项 Rust 测试通过，部分业务覆盖与模块测试重叠。发现导入含偏移时区时间排序缺陷，已修复并通过回归。
- 独立 CLI 8 项本地参数/JSON 验证，未发 Socket 请求。
- npm audit（生产和完整前端依赖）报告均为零已知漏洞；这不是安全保证，发布前应重新检查。
- 前端 26 项 React mock IPC 交互测试与 TypeScript/Vite 生产构建通过。
- Windows GNU Tauri cargo check 已成功，代表类型检查/跨平台编译检查，未安装或运行。

## 未通过 / 未运行

- AF_UNIX 最小探针实际得到 `PermissionError(1, Operation not permitted)`。未重试绕过、未换 TCP 伪装；实际双进程 CLI↔桌面通信、重连/异常退出场景未运行。
- Linux Tauri 原生检查失败：缺 gio-2.0 及相关 GTK/WebKit 开发依赖。未验证本机 GUI。
- Windows release 首次构建失败：磁盘 ENOSPC；仅清理本任务生成的缓存后重试成功。目标 x86_64-pc-windows-gnu，desktop custom-protocol 和 CLI 完整链接通过，首次完整构建耗时 9m01s，安全修复后的最终构建再次通过（3m51s）。生成 PE 文件但未在 Windows 执行，不代表安装/运行验收。
- Windows/macOS 真实运行、OS 凭据库写读、真实模型服务、真实图像生成、原生保存对话框、DPI/窄窗视觉检查尚未验证。
- 未完成安装包原生安装/启动验收。没有以浏览器 mock 替代 Tauri 运行验收。

详细独立报告见 `docs/QA-INDEPENDENT.md`，代码与执行日志见 `tests/qa`。`aggregate-final.log` 保存 fmt/Clippy/工作区测试输出。真正可交付产品仍需在允许 AF_UNIX 且有桌面依赖的目标机器上执行 README 中真实运行验收；当前源码包标为检查点。

最终安全复核还修复了 Windows 对已有非 Socket 文件的错误清理风险、CLI 文件类型检查与打开之间的竞态、恶意备份历史对象导致界面异常以及大批结果的物化内存边界。Windows 通过 no-follow 句柄校验 AF_UNIX tag 和文件身份，并通过同一已验证句柄删除；未运行其本机测试。原生权限缩小至事件监听/取消监听、窗口销毁及文件选择器。

额外真实 SQLite 容量冒烟：写入并重新打开1500条合成提示词（每条约920字符正文），按FTS+分类+标签组合分页，匹配150条并正确取第2页25条。一次云端记录：插入2.226秒，过滤分页34.9毫秒。测试代码与 volume-run.log 随源提供；这是该环境单次测量，不是目标机器性能保证，也不包含 GUI/Socket。

本次云端实际开发与验证截至 2026-10-17 02:26 UTC，约33分钟，未满足用户要求的六小时，也未完成真实桌面与 Socket 验收。源码属于可继续验证的完整实现检查点，不标注为已通过产品化验收。

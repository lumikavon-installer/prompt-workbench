# 页面遍历、修复与回归记录

执行日期：2026-10-22。项目：Prompt Workbench。主流程为端到端测试，使用独立测试数据目录；未读取 API Key，未发送真实模型请求，未修改用户的开机启动注册。

## 结论与范围

分别派生 8 个页面验收 subagent，完成提示词库四视图、分类管理、编辑与优化、版本与记录，以及设置的桌面偏好、模型服务、备份与迁移、本地服务页面检查。有效入口为 `http://127.0.0.1:1435/`。浏览器检查使用本地内存 fixture，并在报告中逐项区分 UI 验证与原生集成验证。

首轮受错误端口和子 Agent 浏览器包装层会话冲突影响的记录没有计入通过数。切换至已验证的独立 agent-browser CLI 会话后，8 个页面合计实际执行 **248 项检查：初次 240 通过、8 条失败观察**。这 8 条观察对应 7 个独立问题，修复后由另一个独立 subagent 实际复验，**8/8 全部通过**。报告中的首次失败记录保留，最终状态以独立回归为准。

这是一轮界面和本地集成质量检查，不等同于所有外部服务、系统配置和人工输入情形的发布认证。

## 按页面验收证据

| 页面 | 实际执行 | 初验通过 / 失败 | 报告 | 修复后状态 |
| --- | ---: | ---: | --- | --- |
| 提示词列表：全部、收藏、最近、归档 | 51 | 51 / 0 | [列表逐控件记录](../tests/qa/page-audit/library-verified.md) | 分页回退、计数、筛选空态、未保存保护通过 |
| 分类管理与菜单 | 35 | 34 / 1 | [分类逐控件记录](../tests/qa/page-audit/categories-verified.md) | 重命名取消后的焦点恢复通过 |
| 编辑与优化 | 34 | 33 / 1 | [编辑逐控件记录](../tests/qa/page-audit/editor-verified.md) | 查找关闭后的 Ctrl+S、Ctrl+P、Ctrl+N 通过 |
| 版本与记录 | 30 | 28 / 2 | [历史逐控件记录](../tests/qa/page-audit/history-verified.md) | 失败侧状态、同详情重试通过 |
| 桌面偏好 | 25 | 24 / 1 | [偏好逐控件记录](../tests/qa/page-audit/preferences-verified.md) | 390px 英文标签布局通过 |
| 模型服务 | 24 | 24 / 0 | [模型逐控件记录](../tests/qa/page-audit/provider-verified.md) | 边界、密钥互斥、busy、确认和取消通过 |
| 备份与迁移 | 29 | 27 / 2 | [备份逐控件记录](../tests/qa/page-audit/backup-verified.md) | 内层取消后焦点与父层 Escape 通过，两条观察为同一缺陷 |
| 本地服务 | 20 | 19 / 1 | [服务逐控件记录](../tests/qa/page-audit/system-verified.md) | 启停完成后的键盘焦点通过 |
| **合计** | **248** | **240 / 8** | [独立最终回归](../tests/qa/page-audit/final-regression.md) | **原 8 条失败全部复验通过** |

独立最终回归提供 13 张 `final-*.png` 截图，均已核验文件非空，并通过 DOM 状态、焦点和 RPC 记录补充截图不能证明的行为。各页面报告另列未执行或原生受限项，这些没有计入 248 项已执行检查。

## 已实施的修复

- **提示词列表**：删除或归档末页最后一项后回到有效页；导航徽标使用总数；场景、标签、分类和特殊视图的空态区分于首次使用；确认放弃未保存修改后重置同一提示词的草稿。
- **分类管理**：新增名称去除首尾空白，纯空白不可提交；错误在管理弹窗内部可见；提交期间防重复操作；从菜单进入重命名时记住原分类，取消后恢复焦点。
- **历史记录**：提示词 revision 变化后重新读取列表；翻页时取消迟到详情的展示并解除 busy；单侧列表失败时保留另一侧成功数据；失败侧显示未知总数，不显示“暂无”或旧分页；详情读取失败的重试重新读取同一详情。
- **模型设置**：测试连接校验超时和重试次数的整数边界；输入新密钥与清除密钥互斥；保存期间禁用表单，避免覆盖等待期间的新编辑。
- **本地服务**：刷新与启停共享 busy 和请求保护；状态读取失败时显示未知并禁用操作；刷新可恢复；完成键盘操作后恢复原按钮焦点。
- **弹窗与快捷键**：初始焦点位于 dialog 容器时，Tab / Shift+Tab 留在弹窗内；原焦点丢失时回到父 dialog；应用级弹窗判断不再把 Monaco 隐藏的查找 dialog 当作阻塞弹窗。
- **窄屏布局**：640px 以下设置标签使用两列，避免英文单词末尾单字母折行。

产品改动集中于 `ui/src/App.tsx`、`Editor.tsx`、`HistoryPanel.tsx`、`SettingsPanel.tsx`、`SystemPanel.tsx`、`components.tsx`、`settings-tabs.css`。新增 `ui/src/PageAudit.test.tsx`，覆盖 28 项回归情形。

## 自动化检查

| 检查 | 结果 | 证据 |
| --- | --- | --- |
| `npm --prefix ui test` | **119/119 通过，10 个测试文件** | 在 91 项原有测试基础上新增 28 项；包括异步竞态、失败恢复、分页、键盘和焦点 |
| `cargo test --locked --workspace` | **83 项通过，2 项真实 Socket 测试默认 ignored** | [Rust 测试日志](../tests/qa/page-audit/rust-tests.log) |
| `cargo test --locked -p prompt-transport --test socket_runtime -- --ignored` | **另行实际执行 2/2 通过** | 真实 AF_UNIX 协议、锁、停止与重启；未把 ignored 计为通过 |
| `cargo fmt --all -- --check` | **通过** | [格式检查日志](../tests/qa/page-audit/fmt-final.log) |
| `cargo clippy --locked --workspace --all-targets -- -D warnings` | **通过** | [Clippy 日志](../tests/qa/page-audit/clippy-final.log) |
| TypeScript / Vite / Tauri release 与安装包 | **通过：exe、MSI、NSIS 均已生成** | [最终构建日志](../tests/qa/page-audit/release-final.log) |
| 新构建 Windows 桌面与单实例冒烟 | **12 项桌面检查通过；8 次快速启动仅留 1 个响应实例** | [桌面冒烟](../tests/qa/page-audit/native-smoke-final.log)、[单实例冒烟](../tests/qa/page-audit/single-instance-final.log) |

Monaco 已按需加载并本地打包。构建会报告 Monaco chunk 大于 500kB 的体积提示；本轮没有为消除提示而扩大编辑器改造范围。

## 已完成的真实桌面集成验证

桌面 Tauri/WebView2 程序使用 `tests/qa/page-audit/native-data`，没有使用用户默认数据目录，也没有用浏览器 fixture 冒充本地数据库。

| 行为 | 真实结果 / 证据 |
| --- | --- |
| 空库新建 | UI 创建提示词，列表总数从 0 变 1 |
| 标题、描述、正文、标签保存 | 真实 Monaco 键盘输入和 Ctrl+S，SQLite revision 递增至 3 |
| 历史列表与只读详情 | 显示版本 1、2 与当前版本 3，[原生历史截图](../tests/qa/page-audit/native-history.png) |
| 语言切换 | 桌面设置切为英文后全界面即时更新，用户正文保持中文；随后回切中文 |
| Socket 停止与启动 | UI 按钮切换到“启动本地服务”，再启动恢复；真实 Socket 测试另行通过 |
| Windows 保存对话框导出 | 实际点击导出，通过本进程的 Windows Common Dialog 选择路径并读回，生成 [native-backup.json](../tests/qa/page-audit/native-backup.json)，1656 bytes |
| Windows 打开对话框导入 | 实际点击导入，选择上述文件，界面二次确认后显示“导入 1 条记录”，总数从 1 变 2，[原生导入截图](../tests/qa/page-audit/native-backup-import.png) |

原生对话框首先通过 computer-use 检查，随后使用仅限定本次测试 PID 的 Win32 控件助手填写并读回文件路径，再触发原生确认按钮。助手为 [native-dialog.py](../tests/qa/page-audit/native-dialog.py)，没有绕过应用的导出、导入、确认和数据合并处理。

## 验证边界与复现方式

- 真实远程模型的连接与生成没有执行，避免使用或覆盖用户配置及产生外部调用；确认、取消、错误、采纳、撤销等 UI 流程已用明确标识的合成响应验证。
- 未开启系统开机启动；相关表单与保存负载已检查，不能据此声称操作系统启动项注册已验证。
- 原生中文输入法组合输入、超大文档性能、特定外部模型行为等仍见各页面报告的 blocked / 未执行清单。
- 源目录不是 Git 仓库，因此没有创建提交或提供 Git diff。
- 测试预览服务 1435 已停止；正式桌面程序保留运行。浏览器 fixture 仅用于测试，未注入产品源码。

最终构建已成功并启动，进程 **84504** 已核验 `Responding=true`，使用独立测试数据目录 `tests/qa/page-audit/native-data`。重新启动后读回 2 条已持久化提示词。最终 WebView2 中实际操作 Ctrl+F → Escape → 描述框 Ctrl+S，保存状态成功、revision 递增至 4；Ctrl+P 仍聚焦搜索。[最终桌面截图](../tests/qa/page-audit/native-final-desktop.png) 已查看并核验为 139579 bytes。测试浏览器会话及预览服务已关闭。

可直接运行 [prompt-workbench.exe](../target/release/prompt-workbench.exe)。安装包为 [Windows NSIS 安装包](../target/release/bundle/nsis/Prompt%20Workbench_0.1.0_x64-setup.exe)（5621226 bytes）及 [Windows MSI 安装包](../target/release/bundle/msi/Prompt%20Workbench_0.1.0_x64_en-US.msi)（7630848 bytes）。

本次门禁结论：**限定于上述界面与本地桌面验证范围，pass**。远程模型、系统开机启动和人工输入法验收保持未验证，不将本轮结论外推为全面发布就绪。

报告计数、截图及最终构建证据的复核说明见 [报告证据复核](../tests/qa/page-audit/report-review.md)。

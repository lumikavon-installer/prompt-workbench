# 设置：备份与迁移 — 实际 UI 补验

结论：**UI-only 部分通过，有 1 项已复现焦点缺陷（2 个失败检查）**。本轮实际执行 **29 个检查：27 passed、2 failed**；另列 **3 个 blocked 原生集成检查**，未计入实际执行数。检查数是下表的断言项数，不是独立端到端流程数。首轮 backup.md 的 0 执行/全阻塞结论由本报告补充，不能将本轮结果解读为原生备份集成通过。

## 环境与执行

- 项目：Prompt Workbench，地址经本轮 `get url` 再核实为 `http://127.0.0.1:1435/`。
- 独占 CLI session：`page-cli-backup`。首命令严格使用 `agent-browser --session page-cli-backup --init-script tests/qa/browser-fixture.js open http://127.0.0.1:1435`，随后 `snapshot -i`。
- 仅通过 PowerShell 执行 agent-browser；未加载 native 扩展，未接管 qa-* 或默认会话。
- 每次有效 click/press 后都刷新 snapshot，使用当时有效 refs；反馈正文与焦点另以只读 eval 采集，因为 `snapshot -i` 不显示全部静态 status/alert 内容。
- 首次 `click @e4` 被 PowerShell 当作 splatting，CLI 报缺参数。仅执行一次 `get url`/`snapshot -i` 恢复；之后 refs 全部加引号，后续 CLI 无失败、无恢复循环。此命令错误不计产品用例失败。
- 当前页面 eval 安装独立 synthetic dialog/backup RPC 包装，保留其余共享 fixture 调用。复现副本：[backup-verified-fixture.js](backup-verified-fixture.js)。未修改共享 fixture 或产品源码。
- 最终调用记录：[backup-verified-evidence.json](backup-verified-evidence.json)：3 次 save、7 次 open、2 次 export RPC、3 次 import RPC，共 15 次；结束时无 pending、无剩余 queued 响应。
- 本轮没有真实 Socket、模型请求、外网、真实凭据、其他项目数据操作；未跑全量测试、改依赖或停止 1435。
- 已执行 `agent-browser --session page-cli-backup close`，CLI 返回 `✓ Browser closed`。

## 逐项结果

以下 passed 均仅代表实际浏览器 UI 在合成返回值下的行为。

| # | 控件 / 检查 | 状态 | 实际操作与结果 |
|---|---|---|---|
| 1 | 设置 → 备份与迁移 | passed | 点击设置和该 tab，aria-selected 正确；显示导入/导出按钮及密钥不进备份、导入前先备份说明。 |
| 2 | 导出保存参数 | passed | 点击导出，拦截到 plugin:dialog\|save；标题“导出提示词备份”，JSON 过滤，默认 `prompt-workbench-2026-10-22.json`。仅核对传参，未显示原生文件对话框。 |
| 3 | 保存选择等待禁用 | passed | 延迟 save 返回，snapshot 显示导入、导出均 disabled；DOM disabled 均为 true。 |
| 4 | 取消保存选择 | passed | save 返回 null；无 backup RPC、无成功/错误反馈，两个按钮恢复。 |
| 5 | 导出路径传递 | passed | save 返回 `C:/ui-only/export.json`，仅调用一次 backup.export_file，params.path 精确一致。 |
| 6 | 导出 RPC 等待禁用 | passed | 延迟 export RPC；两个按钮持续 disabled。 |
| 7 | 导出成功反馈 | passed | RPC 成功后 role=status 为“备份已保存到：C:/ui-only/export.json”，两个按钮恢复。 |
| 8 | 导出失败反馈 | passed | 合成拒绝 UI_ONLY_EXPORT_DENIED；role=alert 显示该消息，旧成功反馈消失，两个按钮恢复。 |
| 9 | 导入文件选择参数 | passed | plugin:dialog\|open 收到“选择提示词备份”，multiple:false、directory:false、json 过滤。仅核对传参。 |
| 10 | 文件选择等待禁用 | passed | 延迟 open 返回，两按钮均 disabled，开始新动作时旧错误清除。 |
| 11 | 取消文件选择 | passed | open 返回 null；仅父设置存在，无 import RPC、无确认框、无错误，两个按钮恢复。 |
| 12 | 选择文件后的确认内容 | passed | 合成 Windows 分隔符路径显示 basename“迁移备份.json”；另以 POSIX 路径验证后续文件名。说明包含合并、重复 ID 创建副本、不覆盖、可信来源。 |
| 13 | 二次确认取消按钮 | passed | cancel.json 确认框点击“取消”；只关闭内层，import RPC 仍为 0。焦点问题另计 #19。 |
| 14 | 二次确认关闭 X | passed | close.json 确认框点击内层 X；只关闭内层，import RPC 仍为 0。 |
| 15 | 二次确认 Escape 隔离 | passed | 在内层“确认”按钮上按 Escape，只关闭内层，父设置保留，import RPC 为 0。 |
| 16 | 内层初始 Shift+Tab | passed | 确认框初始焦点为 DIV/dialog；立即 Shift+Tab 后为该确认框“确认”按钮，未跳入父设置。首轮 BAK-C1 候选在当前代码未复现。 |
| 17 | 内层正向 Tab 回环 | passed | 从末尾“确认”按 Tab，焦点到内层 aria-label=关闭按钮。 |
| 18 | 内层反向 Tab 回环 | passed | 从首个关闭按钮按 Shift+Tab，焦点回内层“确认”。 |
| 19 | 取消后焦点回到导入按钮 | failed | Escape、取消按钮、X 三种方式均实测 activeElement 为 BODY，未回导入按钮，也未留在父 dialog；见 BAK-V1。 |
| 20 | 取消后继续 Escape 关闭父设置 | failed | #19 后不点击其他控件，再按 Escape，父设置仍在、焦点仍为 BODY；与 #19 属同一缺陷。 |
| 21 | 二次确认确认按钮 | passed | success.json 点击“确认”；内层关闭，backup.import_file 仅调用一次且 path 精确正确。 |
| 22 | 导入 RPC 等待禁用 | passed | success.json 和 invalid.json 两轮 hold 均看到两按钮 disabled。 |
| 23 | 导入成功计数反馈 | passed | reply({imported:3}) 后 status 为“备份导入完成，导入 3 条记录”；无错误、按钮恢复。 |
| 24 | 成功后刷新工作空间 | passed | 对比 fixture 调用游标，成功后新增 prompts.list（offset:0、limit:50）及 categories.list。只证明刷新触发，数据仍为合成。 |
| 25 | 导入失败反馈与恢复 | passed | invalid.json 确认后合成拒绝 UI_ONLY_INVALID_BACKUP；alert 正确，无旧 status、无刷新调用，两按钮恢复。 |
| 26 | 失败后重试与零计数 | passed | 再导入 retry-zero.json，确认并返回 imported:0；显示“备份导入完成，导入 0 条记录”，alert 清除。 |
| 27 | 父 Modal 初始双向回环 | passed | 关闭并重新打开设置，初始焦点 DIV；Shift+Tab 到可见“保存桌面偏好”，Tab 到父关闭按钮；未进入隐藏面板。 |
| 28 | 父 Modal 正常 Escape 与还焦 | passed | 在父关闭按钮上按 Escape，设置关闭，焦点回主页面“设置与数据”按钮。证明 #20 与内层关闭后丢焦点有关。 |
| 29 | 当前视口视觉与截图 | passed | 1258×566 下实际查看截图：设置面板、说明、两个按钮、成功反馈无裁切或覆盖。未把此结果外推为所有小屏通过。 |
| 30 | 原生文件对话框选择/取消 | blocked | 本轮只模拟 plugin:dialog 返回值；未加载 native，不声称系统文件选择器通过。 |
| 31 | 真实导出文件、内容及密钥排除 | blocked | backup.export_file 为内存响应，未写业务备份文件，未核验磁盘 JSON 或真实密钥排除。截图落盘不等于备份落盘。 |
| 32 | 真实导入/合并/重复 ID 副本/持久化 | blocked | import 计数、成功和失败均合成；未操作数据库、真实损坏备份或重复 ID。 |

## 缺陷 BAK-V1：导入确认取消后焦点落到 BODY

- 建议优先级：P2。UI-only 已复现；原生 Tauri 文件对话框关闭时的焦点恢复仍需原生环境补证。
- 复现：设置 → 备份与迁移 → 点击导入（真实 click）→ plugin:dialog 合成返回路径 → 确认框出现 → 按 Escape / 点击取消 / 点击内层 X。
- 预期：仅取消导入，焦点回导入按钮或父设置中的合理控件；随后 Escape 可继续关闭父设置。
- 实际：三种取消途径后均 `document.activeElement.tagName === 'BODY'`，仍有一个“设置与数据”dialog。以 Escape 取消后紧接着再按 Escape，父设置不关闭。
- 影响：键盘用户丢失上下文；父 Modal 的键盘处理依赖事件所属 dialog，此时 Escape 不生效。
- 源码关联：`ui/src/SettingsPanel.tsx:64` 的 busy 会禁用触发按钮，`:193` 等待 open，`:194` 设置 backup 打开确认；`ui/src/components.tsx:20` 只记录当前 activeElement，卸载时直接 prior?.focus()，未保证回到仍挂载的父 dialog。上述是原因分析，不将 native 对话框实际行为当成已验证事实。
- 修复方向：为导入确认显式保存触发控件并在取消时恢复；或让 Modal 在 prior 不可聚焦/不在父 dialog 时提供合理回退，并验证禁用期间的时序。本轮按要求未改产品。
- 已排除旧候选：内层初始 Shift+Tab、Tab 回环和 Escape 双层隔离都通过，不能继续报告旧 BAK-C1 未修复。

## Artifact 与限制

- 截图：[backup-verified.png](backup-verified.png)，实际显示失败后重试导入 0 条记录的成功反馈。
- 通过 CLI screenshot 生成，再以 PowerShell `Get-Item tests/qa/page-audit/backup-verified.png | Select-Object FullName,Length,LastWriteTime` 核验：**86,724 bytes**，时间 **2026-10-22 09:58:09**（环境本地时间）；随后用 read 打开并检查可视内容。CLI 无 wrapper artifactVerification，本报告不虚构该字段。
- 独立 fixture 仅在本会话页面追加 invoke 包装，返回值对应 SettingsPanel 实际使用的方法和形状。缺少预排响应会明确报 QA_FIXTURE_RESPONSE_NOT_QUEUED；本轮没有遇到这种错误，也没有把共享 fixture 的缺方法当作产品缺陷。
- 本轮未覆盖所有小视口、非桌面入口禁用、无 imported 字段的成功返回、原生权限/磁盘/数据库等。表中的 disabled 通过针对本轮实际等待态。

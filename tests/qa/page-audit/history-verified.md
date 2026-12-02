# 「版本与记录」实际 UI 补验

结论：**完成实际 UI 验收，存在 2 项未通过问题，不能判定整页全部通过。** 共列 32 项检查，实际执行 30 项：passed 28、failed 2、blocked 2。计数按下表每行一项；工具定位失败不计作产品失败，也不计作额外完成用例。

## 环境、范围与证据

- 正确项目：Prompt Workbench，`http://127.0.0.1:1435/`。只使用 PowerShell 执行 `agent-browser --session page-cli-history …`，独立新会话。首命令带 `--init-script tests/qa/browser-fixture.js open http://127.0.0.1:1435`，随后执行 `snapshot -i`。没有加载 native 扩展、接管父会话或其他页面。
- 产品源码及共享 fixture 只读；没有修改依赖，没有运行全量测试，没有停止 1435。
- 操作方式：真实 CLI click/press/fill，每次 click/press 后重新获取 snapshot。部分 snapshot 输出筛选为相关控件；空态、role=status、readonly、active 行、RPC 调用参数通过当前页面 eval 补充读取。
- 截图：`history-verified.png`（最终 1440×1200 视口），`Get-Item` 验证 **120837 bytes**；附加错误现场 `history-verified-error.png`，验证 **56700 bytes**。CLI 无 wrapper artifactVerification，本报告以实际截图命令成功及落盘 Length 为证据。
- 最后执行 `agent-browser --session page-cli-history close`，返回 `Browser closed`。

## UI-only fixture 范围

共享 fixture 原本版本和调试记录均为空，先在页面验证两种空态，再仅在本会话 `window.__TAURI_INTERNALS__.invoke` 包装内存 RPC。与 `crates/core/src/lib.rs` 的真实 `versions.list/get/restore`、`debug.list/get` 返回形状对照：版本详情使用 `snapshot: Prompt`，列表使用摘要，分页传 `id/limit:50/offset`；恢复传 `id/version_id/revision`，先保存当前快照再增加 revision 并返回 Prompt。

合成数据：当前 revision 52，历史 revision 51 到 1 共 51 条；调试记录 51 条，包含 local、provider、失败记录、变量参数、耗时及纯文本结果。历史正文为 81 行，用于内部滚动。以搜索触发列表刷新并重新选择卡片后，确认 React 页面当前版本为 52，再执行恢复；注入后最初页面仍持有旧 revision 1 的阶段不用于恢复结论。恢复成功后内存当前 revision 为 53，历史新增 revision 52，总数 52。

延迟请求通过内存 pending Promise 手动释放，错误通过方法级 `qa_injected` 返回。无真实凭据、外网、Socket、数据库持久化或模型调用。合成模型名称为 `synthetic-text`，输出仅 UI 样例。没有把共享 fixture 未实现的方法当成产品缺陷。

## 逐项结果

| # | 控件/场景 | 状态 | 实际结果与证据 |
|---|---|---|---|
| 1 | 「版本与记录」入口 | passed | 从提示词卡片进入后点击标签，selected 正确，显示历史介绍与两组列表。 |
| 2 | 版本空态 | passed | 原共享 fixture 下完整 snapshot 显示「版本历史 · 0」「暂无版本记录」。 |
| 3 | 调试空态 | passed | 同页显示「调试记录 · 0」「暂无调试记录」。 |
| 4 | 历史列表读取状态 | passed | 延迟 debug.list 后点击重试，页面 role=status 为「正在读取历史…」；释放后结束。此项验证重新加载，不声称捕获首次瞬时加载。 |
| 5 | 版本列表序号/时间/总数 | passed | 初次合成列表显示总数 51、首条版本 51、日期及「查看差异 →」，每页 50 条。 |
| 6 | 版本行选中 | passed | 点击首行后 `.history-row.active` 对应版本 51。 |
| 7 | 历史正文只读 | passed | readonly=true；聚焦历史 textarea 后真实按 X，未改动正文，无 dirty；未使用 fill 强行改只读值。 |
| 8 | 当前正文只读 | passed | readonly=true；聚焦当前正文并按 X，仍为「请评审 {{主题}}」。 |
| 9 | 长正文内部滚动 | passed | 聚焦历史版本 2 后按 Control+End；视图显示尾部第 70–80 行，仍 readonly。 |
| 10 | dirty 提示和恢复禁用 | passed | 修改标题为带 dirty 后，「恢复此版本」disabled，出现「请先保存当前修改再恢复版本。」；还原标题后可恢复。 |
| 11 | 当前 revision 对应恢复禁用 | blocked | 正常真实 API 的 versions 保存旧快照，当前 revision 没有对应历史行；未为覆盖该分支注入不符合正常生命周期的相等 revision 数据。仅源码有该防御性条件，不能计 UI 通过。 |
| 12 | 恢复确认标题和说明 | passed | 点击恢复后显示「恢复版本 51？」及以历史内容创建新版本、保留当前版本的说明。 |
| 13 | 恢复取消按钮 | passed | 点击实际取消按钮关闭弹窗；未提交恢复。 |
| 14 | 恢复弹窗关闭按钮 | passed | 点击 aria-label=关闭，弹窗关闭。 |
| 15 | Escape 与返回焦点 | passed | Escape 后 dialog 不存在，焦点回到「恢复此版本」；此阶段 restore 调用为 0。 |
| 16 | 弹窗初始 Shift+Tab | passed | 刚打开即按 Shift+Tab，焦点位于弹窗内「确认」，未逃逸至背景。 |
| 17 | 确认恢复 | passed | 实际点击确认，RPC 参数为 fixture-one / history-v51 / revision 52，返回当前 revision 53，正文为被恢复历史内容。 |
| 18 | 恢复后刷新历史 | passed | 无切换标签即出现「版本历史 · 52」「当前版本 53」；调用日志显示 restore 后跟随 versions.list 与 debug.list，新增旧 revision 52。原静态报告 H1 已复验通过。 |
| 19 | 恢复失败提示 | passed | 注入 versions.restore 错误并确认，页面和全局错误区显示 UI-only versions.restore failed，当前 revision 保持 53。 |
| 20 | 版本分页上下页与范围 | passed | 实际点下一页/上一页：1–50 / 51 ↔ 51–51 / 51；首/尾按钮禁用正确。恢复后末页为 51–52 / 52，只有版本 2 与 1。 |
| 21 | 调试分页上下页与范围 | passed | 实际点下一页/上一页：1–50 / 51 ↔ 51–51 / 51，首/尾禁用正确；与版本 offset 独立。 |
| 22 | 详情读取 busy | passed | 延迟 versions.get 后点击版本行，role=status 为「正在读取记录详情…」，pending=1。 |
| 23 | 详情延迟期间跨列表翻页 | passed | 请求未返回时点调试下一页，详情 busy 立即清除；释放旧请求后 status 仍为空，无陈旧详情回填。原静态报告 H2 已复验通过。 |
| 24 | 本地调试详情 | passed | 点击本地预览，显示「本地调试记录 ·版本 51 · 本地预览」及合成调试正文 0。 |
| 25 | 调试详情正文只读 | passed | textarea readonly=true；聚焦并按 X 后仍为合成调试正文 0。 |
| 26 | 参数与变量展开 | passed | 实际点击 summary，完整 snapshot 为 expanded=true，显示 variables.主题=UI-only、temperature=0.7。 |
| 27 | 模型调试结果 | passed | 点击 provider 记录，显示版本 50、123 ms、模型 synthetic-text、合成模型输出 1。 |
| 28 | 失败调试记录详情 | passed | 点击带「失败」记录，详情 role=alert 显示 synthetic_failure: 合成调试失败，并保留正文及参数。 |
| 29 | 单侧列表失败保留成功侧、列表重试恢复 | passed | debug.list 失败时版本末页 2 行保留；反向 versions.list 失败时 50 条调试记录保留。清除错误后实际点历史错误区重试，列表恢复。H3 中成功结果丢失及无重试部分已修复。 |
| 30 | 区分列表读取失败与真正空态 | failed | 两方向均复现错误提示与「暂无…记录」同时出现，并保留失败侧旧总数和分页。见 HV-1。 |
| 31 | 详情错误旁的重试行为 | failed | versions.get 失败后清除注入错误，点击该错误旁重试，只发两个 list 请求，不重发 get，错误消失但 diff 仍不存在。见 HV-2。 |
| 32 | 图片输出显示及交互 | blocked | 本轮 provider fixture 为 text、images=[]，没有执行图片分支；未访问外部图片资源，不能把纯文本结果算作图片验收。 |

## 实际复现缺陷

### HV-1 — P2：列表读取失败仍显示空态，并保留旧总数/分页

位置：`ui/src/HistoryPanel.tsx` 的 load 失败分支仅清空对应数组，未区分失败和真正空；渲染根据 `!versions.length` / `!runs.length` 显示「暂无」，total 保留上次值。

复现 A：已有版本 52 条、调试 51 条；让 debug.list 返回错误，点击版本下一页触发加载。实际版本末页 2 行保留，但同时显示 debug.list failed、「调试记录 · 51」、「暂无调试记录」及调试分页。

复现 B：恢复加载成功后让 versions.list 返回错误，点击版本上一页。实际 50 条调试记录保留，但版本区域显示「版本历史 · 52」「暂无版本记录」及版本分页。清除错误并点重试后恢复。

预期：失败区域明确显示读取失败与重试；不要使用表示真实零条数据的空态，也不要让旧计数/分页看起来是这次请求的有效结果。建议分别保存两侧错误状态，渲染时区分 error、empty、loaded。不是 fixture 缺方法，而是有意按现有接口返回错误来验证产品状态。

### HV-2 — P2：详情失败后的“重试”只重读列表，未重试详情

位置：`ui/src/HistoryPanel.tsx` 共用 error 区的重试按钮固定调用 load；selectDetail 的错误也写入同一 error。

复现：让 versions.get 返回错误，点击版本行；显示详情错误，尚无 diff。清除注入错误，记录调用日志起点后点击错误旁「重试」。实际错误消失，新增调用仅 versions.list、debug.list；没有 versions.get，`.diff` 仍不存在。

预期：错误旁重试应重试失败的详情，或明确标注仅刷新列表并保留重新打开详情的指引。建议保存失败操作/选中 id，详情重试重新执行 selectDetail。此次只实测 versions.get；debug.get 使用同一逻辑但未重复注入，不能另计一次 UI 失败。

## 工具与覆盖限制

本轮 daemon 正常，无 native 并发配置故障。出现过 PowerShell 未引号保护 @ref 导致参数缺失、一次旧 ref 失效、CLI 文本选择器定位失败，以及 Monaco 输入区和固定 footer 遮挡点击点。这些是工具/定位异常，未记为产品缺陷；后续使用当前 snapshot refs、页面 focus 后真实按键，或 scrollIntoView 后点击完成可达操作。没有执行 daemon 恢复循环；实际存在多次定位失败及后续 snapshot，故不声称所有 CLI 命令一次成功，也不将该过程算作严格零失败自动化回放。

没有实际覆盖窄视口、图片、剪贴板复制、全部 Tab/Enter 路径、debug.get 错误或恢复请求期间重复提交；这些不在已通过结论内。首次空态用原 fixture 完成，后续恢复/分页/错误均为本页面内存合成验证。用户提供的 23 项回归测试通过结果未在本轮重跑，也不并入上述执行数。

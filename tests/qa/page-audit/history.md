# 「版本与记录」独立 UI 验收报告

日期：2026-10-17。项目：D:/Desktop/prompt-workbench。范围：ui/src/HistoryPanel.tsx。

结论：**BLOCKED，不能作为页面验收通过依据**。实际完成浏览器交互用例 **0**；计划检查项 24，全部 blocked；源码审查确认 3 项缺陷（尚未浏览器复现）。没有修改产品源码、共享 fixture 或 package，没有发起真实模型调用。

## 环境与证据

仅使用显式独立 session `qa-history`。

1. 按任务原始地址及 init-script 首次 open `http://127.0.0.1:1420`，返回标题 `AI Quick Launcher`。主 Agent 随后确认该端口属于其他项目，并更正为 **http://127.0.0.1:1421**。未对 1420 执行成功的 snapshot、点击、填充、脚本或截图。
2. 后续 snapshot/get url，以及更正后的 open1421（包括 fresh 重试），均失败：`A daemon for session 'qa-history' started concurrently with different daemon configuration. Retry the command so agent-browser can restart it with the requested configuration.`
3. 关闭自己的 qa-history 也报同一错误。没有终止共享进程，也没有操作其他 session。
4. agent_browser_code 设置 session=qa-history，返回：`Browser code requires a published Pi conversation; relaunch without --no-session.`
5. 原生调用的结构化结果保存在 history-open.json、history-reopen.json（若工具在失败时未写文件，则仅工具返回为证据，不能假定文件存在）。未取得正确目标页的成功快照，因此未保存可能属于其他项目的截图。要求的 `tests/qa/page-audit/history.png` **未生成，artifactVerification 未取得**，不能宣称截图验证通过。

## Fixture 与验证限制

只读查看 `tests/qa/browser-fixture.js`；原 fixture 的 versions.list/debug.list 返回空数组，没有完整的历史详情/恢复实现。浏览器阻塞发生在注入扩充历史之前，没有创建、注入扩展 fixture，不能把缺失响应当成产品缺陷。没有原生后端业务验证。下面三项问题依据真实 React 状态逻辑和 Rust API 对照确认，应由主 Agent 修复后用真实应用或 API 形状一致的独立 UI-only fixture复验。

## 逐控件检查表

计数规则：每行是一项计划用例。passed=0，failed（UI实测）=0，blocked=24，实际操作完成=0。源码缺陷独立列出，不计为浏览器实际用例。

| # | 控件/场景 | 状态 | 预期及证据/阻塞原因 |
|---|---|---|---|
| 1 | 版本与记录标签入口 | blocked | 无法取得1421的有效 snapshot；未点击 |
| 2 | 初次历史加载状态 | blocked | 源码 role=status 存在，UI未验证 |
| 3 | 版本历史空态 | blocked | 源码“暂无版本记录”；空fixture未在正确页验证 |
| 4 | 调试记录空态 | blocked | 源码“暂无调试记录”；同上 |
| 5 | 版本行序号/时间/查看差异 | blocked | 列表需合成真实API形状数据；浏览器阻塞 |
| 6 | 版本行选中状态 | blocked | active由selected.id确定；未操作 |
| 7 | 历史正文只读 | blocked | PromptBodyEditor传readOnly；未尝试真实键盘编辑 |
| 8 | 当前正文只读 | blocked | 同上；未验证拷贝、选择与滚动 |
| 9 | 长正文与内部滚动 | blocked | 未取得目标页和布局，不能判断溢出 |
| 10 | 当前revision的恢复禁用 | blocked | 源码按revision相等禁用；未实测 |
| 11 | dirty时恢复禁用及提示 | blocked | 源码存在禁用和提示；未制造脏编辑 |
| 12 | 恢复确认弹窗内容 | blocked | 源码使用Confirm；未打开 |
| 13 | 恢复取消/关闭/Escape | blocked | Modal实现Escape和焦点返回；未实测 |
| 14 | 确认恢复及列表刷新 | blocked | 见H1源码缺陷，未伪造成功 |
| 15 | 恢复失败提示 | blocked | catch同时setError/onError；未注入错误 |
| 16 | 版本分页首尾禁用 | blocked | pager 50条一页；未测试51+记录 |
| 17 | 版本分页上下页与范围 | blocked | 源码offset计算存在；未点击 |
| 18 | 调试分页上下页与范围 | blocked | 源码同上；未点击 |
| 19 | 详情加载时翻页 | blocked | 见H2源码缺陷；需要延迟get响应复验 |
| 20 | 本地调试详情只读正文 | blocked | 调试详情get形状已与core代码对照；未操作 |
| 21 | 模型记录输出/耗时/模型名 | blocked | 未注入合成provider记录，未调用真实模型 |
| 22 | 参数与变量details展开 | blocked | 原生details/summary存在；未点击和键盘操作 |
| 23 | 调试失败error/图片显示 | blocked | errorText/SafeImages存在；未验证错误与图片 |
| 24 | 错误态、重试、Tab/Shift+Tab/Enter及窄视口 | blocked | 见H3；无正确目标页，键盘/布局均不能判通过 |

## 源码确认问题（未浏览器复现）

### H1 — P2：恢复成功后历史列表/总数不刷新

位置：HistoryPanel.tsx:68 的load effect依赖只有 `prompt.id, versionOffset, runOffset`；恢复回调位于约231行。Editor.tsx:237 持续渲染HistoryPanel，onRestore=onSaved；App.tsx的saved调用setSelected(p)，Editor key为selected.id。真实恢复API `crates/core/src/lib.rs:212` 会先snapshot当前版本，然后增加revision并返回同id的Prompt。

复现步骤（待UI复验）：准备当前revision3、历史revision1/2；打开历史；恢复revision1；确认完成；观察总数和行。预期：当前revision4，历史新增恢复前revision3，列表/分页总数立即更新。实际由状态链确定：同id、同offset使load不再调用，versions及versionTotal保留恢复前内容；切换标签重新挂载才刷新。历史页保留打开并点击底部“保存修改”也有相同风险。

建议：历史加载依赖纳入prompt.revision，或恢复成功后显式刷新并合理重置页码/详情；关注最后一页和历史新增后的范围。

### H2 — P2：详情加载期间翻页会永久留下“正在读取记录详情…”

位置：HistoryPanel.tsx:66 cleanup递增detailSequence；selectDetail约70–85行只有序号相同时清除detailBusy；分页约120/175行更新offset并触发上述cleanup。

复现步骤（待UI复验）：准备51条以上版本/调试记录；让versions.get或debug.get延迟；点击详情后立即点击任一下一页；等待详情和列表请求完成。预期：失效详情被取消，加载提示结束。实际由状态链确定：cleanup使旧current失效，其finally不会清除detailBusy；新列表load只管理busy，不重置detailBusy；提示持续存在直到另一次详情请求成功完成。

建议：分页/资源切换时同时重置详情加载状态，或为详情请求单独管理取消及loading归属，避免被失效序号永久锁定。复验交叉翻页（版本详情请求中翻调试页）以及快速切页。

### H3 — P2：单一列表请求失败导致两个列表丢失并显示误导空态，无就地重试

位置：HistoryPanel.tsx:39 使用Promise.all；只有全部成功才setVersions/setRuns；catch仅setError，finally结束busy；约104/154行根据空数组直接显示“暂无”。

复现步骤（待UI复验）：首次打开历史，versions.list成功且有记录，debug.list返回真实错误（反向亦然）。预期：成功列表仍可使用，失败区域显示读取失败和重试；读取失败不能解释为“暂无记录”。实际由状态链确定：Promise.all拒绝使两个set操作都不执行；两组初始空数组都显示暂无记录，成功响应被丢弃；页面无重试控件，只能切换标签重挂载。

建议：列表独立错误/加载状态，或allSettled分别应用成功结果；加入可访问的重试按钮，区分“空”与“读取失败”。

## 交接

主 Agent集中修复；本子任务不修改产品。上述三项是源码确认的真实行为问题，但必须保留“未浏览器复现”标记。页面还需要在浏览器会话工具恢复后完成24项检查、补充有效UI-only数据、截图与artifactVerification；当前不能交付整页UI验收通过结论。

# 编辑提示词与正文优化：实际 CLI UI 补验

结论：在正确项目 `http://127.0.0.1:1435/` 实际完成 **34 项用例**，**33 passed / 1 failed**；另外 **3 项 blocked（本轮未执行）**。确认产品缺陷 **1 个**。所有通过均指 Chromium + 内存 fixture 的 UI 行为，不代表原生 Socket、持久化或真实模型通过。

## 环境和操作证据

- 独占新会话 `page-cli-editor`，首次执行 `agent-browser --session page-cli-editor --init-script tests/qa/browser-fixture.js open http://127.0.0.1:1435`，随后 `snapshot -i`。页面标题为 Prompt Workbench · 提示词工作台，列表有产品评审提示词、写作提纲。
- 全程使用 PowerShell 执行带同一 session 的 CLI；未加载 native 扩展，未接管 qa-* 或默认会话。click/press 后刷新 snapshot；后段为减少输出，对 snapshot 的显示采用 Select-Object -Last，仍实际刷新快照。
- 产品源码只读审查 Editor.tsx、PromptBodyEditor.tsx、PromptOptimizer.tsx、ProviderConsent.tsx；共享 fixture 未修改。未改依赖、未运行测试套件、未停止 1435。
- 控件操作结合 snapshot、DOM 可见文本及 `window.__UI_FIXTURE__.prompts/calls` 内存结果核实。版本从 v1 经按钮保存 v2、普通输入 Ctrl+S v3、Monaco Ctrl+S v4、收藏 v5/v6、后续按钮保存 v7；副本独立 ID fixture-113，归档/还原版本 v2/v3，最终确认删除后仅余原始两条。
- 曾有 CLI 操作错误：PowerShell 未引号 @ref 被解释、Monaco textarea 点击被 view-line 覆盖、误用 inserttext 命令、重挂载后旧 ref 失效、剪贴板读权限拒绝。使用当次 snapshot 检查页面并修正参数/采用 focus 与 keyboard inserttext；未循环重启会话。这些不计产品缺陷。优化失败后按钮滚动到可见区域才点击成功，不据此判定产品缺陷。
- 最后 URL 仍为 1435，页面所有修改已保存、无 error，两条原始记录均未归档。已执行 `agent-browser --session page-cli-editor close`，只关闭自己的会话。

## 逐项结果

| # | 用例 | 状态 | 实际结果 |
|---|---|---|---|
| 1 | 中文标题编辑 | passed | 填入 UI验收中文标题，保存后列表与内存标题一致。 |
| 2 | 空白标题禁用保存 | passed | 填入三个空格，已有其他修改时保存仍 disabled；恢复有效标题后启用。 |
| 3 | 中文描述编辑 | passed | 中文描述验收：编辑与优化，按钮保存后列表/内存一致。 |
| 4 | 分类改为未分类 | passed | 从产品选为未分类，保存后 category 为空，列表显示未分类。命名分类之间互切未扩展验证。 |
| 5 | 场景改为图片生成 | passed | 从文本创作选 image，控件与保存内存 scene=image；未触发图片生成。 |
| 6 | 标签中英文逗号、空格和空项 | passed | 输入 `  中文，alpha, , beta， `，保存后为 `[中文,alpha,beta]`，输入规范化为 `中文, alpha, beta`。 |
| 7 | Monaco 初始加载 | passed | 正文为 `请评审 {{主题}}`，可聚焦，无加载失败提示。 |
| 8 | Monaco 中文输入与 Enter | passed | focus 后 Control+End、Enter、keyboard inserttext，正文增加第二行中文验收 abc，保存内存含 CRLF。此为插入文本，不等于操作系统 IME 验证。 |
| 9 | 长单行自动换行 | passed | 插入126字符单行，DOM渲染为4条 view-line，源输入仍为一条逻辑行。 |
| 10 | Ctrl+F 查找与 Escape | passed | 出现 Find、匹配按钮；查询中文，页面报告 `1 of 1 found for '中文'`，Escape 后查找控件隐藏/disabled。 |
| 11 | 正文复制成功反馈 | passed | 点击复制显示已复制；真实 writeText resolve。浏览器 readText 被拒，未声称回读内容核对通过。 |
| 12 | 复制失败提示 | passed | 仅本页面临时让 clipboard.writeText reject；点击显示复制失败，请手动选择文本；随后恢复方法。 |
| 13 | 字符计数 | passed | 两行正文23字符；清空0字符；长文126字符；采纳合成优化正文17字符。 |
| 14 | 保存按钮、dirty 与 revision | passed | 编辑启用保存并显示有未保存的修改；点击后所有修改已保存，按钮disabled，v1→v2。 |
| 15 | 普通描述框 Ctrl+S（查找前） | passed | 描述改为CtrlS普通输入保存，Control+s 后内存/列表一致，v2→v3。 |
| 16 | Monaco 焦点 Ctrl+S | passed | 增加第二行后 Control+s，保存成功至v4。 |
| 17 | 查找关闭后普通输入 Ctrl+S | failed | Control+f→Escape→修改描述→Control+s，仍dirty且内存描述未变；详见缺陷 E-01。 |
| 18 | 收藏/取消与 dirty 确认放弃 | passed | dirty时点收藏出现确认，确认后丢弃标题草稿并收藏，重新挂载标题回到已保存值、按钮取消收藏；再次点击取消收藏，v5→v6。 |
| 19 | 创建副本 | passed | 新增独立fixture-113并选中，标题追加(copy)，保留正文/元数据，原条目不被替换。后缀由fixture合成。 |
| 20 | 归档与取消归档 | passed | 副本归档后退出编辑、全部列表去除；归档箱可打开并取消归档，归档空态出现，回全部列表副本恢复。 |
| 21 | 永久删除取消与确认 | passed | 首次删除取消，副本仍存在；再次删除确认后编辑关闭，列表/内存仅余原始两条。只删除合成副本。 |
| 22 | 切换条目的 dirty guard 取消 | passed | dirty标题时点写作提纲出现放弃确认；取消后原标题草稿保留。 |
| 23 | 同 ID 确认放弃重置 | passed | 长正文dirty时点当前卡片并确认，恢复已保存两行正文，footer所有修改已保存。 |
| 24 | 设置入口 dirty guard | passed | 长正文dirty时点设置，出现放弃确认；取消后长正文保留。 |
| 25 | 新建入口 dirty guard | passed | dirty时点新建提示词出现放弃确认；取消未创建条目。 |
| 26 | 空正文禁用优化 | passed | Monaco全选退格后0字符，优化按钮disabled；插入正文后启用。 |
| 27 | 优化配置读取失败 | passed | 本页面RPC让provider.get reject，弹窗显示UI_ONLY_CONFIG_FAILURE，确认disabled，可取消。 |
| 28 | 优化配置缺失 | passed | 将内存provider.model暂置空，弹窗提示先配置服务地址与所需模型，确认disabled；随后恢复fixture-text。 |
| 29 | 优化同意勾选、取消和 Escape | passed | 正常配置展示合成服务/模型；初始确认disabled，勾选后启用；Escape可退出，重开须重新勾选。配置失败弹窗也实际点取消。 |
| 30 | 合成优化失败 | passed | 勾选并确认后synthetic RPC reject，编辑器显示UI_ONLY_OPTIMIZE_FAILURE，正文和版本未改变。 |
| 31 | 合成优化预览与取消 | passed | 展示原始/优化正文两个Monaco及放弃/采纳按钮；放弃后正文和v6不变，保存仍disabled。截图为此预览。 |
| 32 | 采纳不自动保存与撤销 | passed | 第二次预览采纳，计数17、dirty出现，但内存仍原正文/v6；Monaco Control+z后dirty清除；后续查找及同ID重开核实正文回原来的两行。 |
| 33 | 副本操作 dirty guard | passed | dirty标题时点创建副本出现放弃确认；取消保留草稿，没有新增副本。 |
| 34 | 归档操作 dirty guard | passed | 同草稿点归档出现放弃确认；取消后两条原始记录均archived=false。最终把标题填回保存值清除dirty。 |
| 35 | 操作系统中文 IME composition | blocked | 本轮采用CLI插入文本，没有真实系统输入法组合输入；不能由中文字符串插入推断IME通过。 |
| 36 | 优化生成中修改正文的 stale 防护/并发busy | blocked | 本轮合成RPC立即resolve/reject，未建立延迟返回场景；源码存在检查，但未计浏览器通过。 |
| 37 | 大文档垂直滚动与加载失败重试 | blocked | 本轮只覆盖126字符自动换行及实际正常加载；未制造Monaco import失败或大文档滚动。 |

## E-01：查找组件关闭后普通输入框 Ctrl+S 失效

- 严重程度：中。编辑内容不丢失，可点击保存按钮，但常用快捷键静默无效。
- 复现：打开任意提示词 → 聚焦Monaco正文 → Ctrl+F → Escape关闭 → 在描述框填入新值 → Ctrl+S。
- 预期：没有业务弹窗时保存描述修改，dirty清除。
- 实际：保存仍启用、footer仍为有未保存的修改。复现时内存savedDescription仍为`CtrlS普通输入保存`，界面描述为`查找关闭后CtrlS验证`。点击保存按钮后才写入并变为v7。
- DOM证据：当时唯一`[role="dialog"]`是Monaco内部`class="editor-widget find-widget"`，`aria-hidden="true"`；并无业务确认弹窗。
- 源码原因：`ui/src/Editor.tsx` 的window keydown在保存前判断 `!document.querySelector('[role="dialog"]')`，会把隐藏Monaco查找组件也当作业务弹窗。
- 建议：将快捷键拦截限定为真正打开的业务Modal，或使用明确的模态状态/作用域，并覆盖查找关闭后的快捷键回归。本任务按要求只报告，不改产品源码。

## 截图与 fixture 限制

- 截图：`tests/qa/page-audit/editor-verified.png`，合成优化结果预览，`Get-Item`确认路径 `D:\Desktop\prompt-workbench\tests\qa\page-audit\editor-verified.png`，**Length=71551 bytes**。CLI无native wrapper artifactVerification，本轮以文件存在与长度确认落盘。
- 共享fixture仅内存数据；保存、复制副本、收藏、归档、删除的后端行为为合成实现，不验证真实Socket、磁盘、跨重启持久化、真实版本历史或原生剪贴板/WebView权限。
- 共享fixture没有provider.optimize_draft实现。本轮在自己的页面包裹`__TAURI_INTERNALS__.invoke`，只对provider.get的人工失败和provider.optimize_draft做synthetic响应。三个优化RPC均记录consent=true及点击时两行正文：1次合成失败、2次合成有效结果；有效响应结构为`{original: params.prompt, prompt: '优化合成正文：明确目标与输出格式。', model: 'UI-only-synthetic'}`，与源码期待结构一致。
- 未将fixture缺方法当作产品bug。服务URL是fixture.example占位值，所有模型路径都在页面内返回或抛错，未发送真实外网模型请求、未使用真实凭据、未操作其他项目。
- 未跑全量或回归测试；用户告知的23项既有测试通过不计入本报告实际执行数。前轮editor.md的0项环境阻塞结果保留，当前报告是1435正确页面的独立有效补验。

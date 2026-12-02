# 提示词列表独立 UI 验收

范围：全部、收藏、最近、归档；源码基线 `ui/src/App.tsx`，补查 `Editor.tsx`、`ContextMenu.tsx`、`crates/core/src/store.rs`。只读产品源码，未修改共享 fixture、依赖或产品文件。

## 执行状态（静态阶段，等待有效入口）

- 隔离会话：`qa-library`，没有使用默认会话或其他测试会话。
- 指定的 1420 返回 `AI Quick Launcher`，不是本项目。主 Agent 后续确认 1421 同样被其他项目占用，已要求停止重试，等待核实后的 16371 地址。
- 浏览器原生扩展还发生 `A daemon for session 'qa-library' started concurrently with different daemon configuration`。`session info` 曾确认自身 daemon PID 87448、`browserLaunched=false`、`pageCount=0`；仅结束该已核实属于本会话的 daemon 尝试恢复，未操作其他会话。
- 尚未成功进入本项目页面，因此 **实际完成本项目交互用例 0，计划 32 项目前全部 blocked**。静态检查不计 UI passed，fixture 模拟成功也不计原生业务 passed。
- 截图 `tests/qa/page-audit/library.png` 尚未生成，无法提供 verified artifactVerification；不会将其他项目或空白页截图冒充本页证据。
- 当前工具目录没有 hashline read/edit；已向主 Agent 说明，只使用可用的 read 读取源码；报告是新文件，使用 write。

## 可确定的源码缺陷

### LIB-01 / P2：删除末页最后一条后落入无法返回的空页

复现准备：51 条符合条件的提示词（共享 fixture 只有 2 条，须扩充本会话合成数据或由真实桌面准备）。

步骤：全部列表 → 下一页（offset=50）→ 右键该页唯一卡片 → 删除提示词 → 确认。归档该唯一条目同样能触发。

期望：自动回退到有效页，显示剩余 50 条；至少保留上一页导航。

源码确定的实际结果：`mutate()` 成功后仅 `load()`，没有校正 offset；load 得到 `items=[]、total=50`，空状态出现，同时 `total > 50` 为 false，分页消失，无法通过上一页返回。必须改变筛选/导航才能重置 offset。

证据：`App.tsx:43` offset 状态；`:106` 仅筛选变化重置 offset；`:206` mutate 后刷新路径；`:476` 空列表；`:539` 分页显示条件；`:543` 上一页依赖现存分页。真实后端 `store.rs:250` 独立 count、`:267` 应用 offset，可证不是 fixture 缺陷。

建议：加载结果后，若 total>0 且 offset>=total，把 offset 校正至 `floor((total-1)/50)*50`；total=0 重置0，并重新加载。也可以在 offset>0 时保留返回入口。

验证级别：源码确定；浏览器尚未复现。

### LIB-02 / P2：导航数量显示当前页条数，翻页后产生错误总数

步骤：准备 51 条 → 全部列表。导航徽标为 50，而标题总数为 51；下一页后导航徽标变为 1。收藏/最近/归档超过一页也相同。

期望：同一视图的导航数量在翻页时保持该视图总数。

实际代码：导航使用 `items.length`（`App.tsx:341`），标题使用 `total`（`:414`）。

建议：若徽标用于当前过滤结果数量，改为 total；若用于整个视图总数，分别请求视图计数并明确筛选语义。

验证级别：源码确定；浏览器尚未复现。

### LIB-03 / P3：筛选无结果时显示首次使用引导

步骤：已有数据 → 场景选“图片生成”，或输入没有匹配项的标签/选择空分类 → 保持搜索框为空。

期望：提示“没有符合筛选条件的提示词”，提供清除筛选入口。

实际代码：空状态只按 query 判定；query 为空时一律“从一个好提示词开始”，展示创建提示词（`App.tsx:476` 起）。筛选后“没有数据”被误报成库尚未建立。

建议：将 query/category/scene/tag 任意非空视作筛选状态；展示清除筛选操作。真实产品同样适用，与 fixture 是否实现 tag 过滤无关。

验证级别：源码确定；浏览器尚未复现。

## 待交互确认的问题（不计确定缺陷）

- 标签建议只由当前页 `items.flatMap(tags)` 生成（App.tsx:299），超过50条时其他页独有标签不会出现在 datalist，筛选自身也会缩小建议集合。输入任意标签仍可触发后端正确筛选，应评估是否需要全库标签查询。
- 已修改的同一提示词再次点击自身卡片 → “放弃未保存”确认：`openPrompt()` 设置 selected，但 Editor 同 id 不重挂载，且 `Editor.tsx:44` 起合并策略保留本地已改字段，可能导致用户确认放弃后草稿仍保留。需实测，不能仅按静态路径宣告数据丢失。
- 右键收藏当前脏提示词也先询问放弃，之后 Editor 合并策略保留编辑，文案与行为可能不一致。需实测。

## 逐控件验收矩阵

以下 blocked 均由尚无有效本项目入口导致；静态证据仅表示实现存在，不等于 UI 通过。

| # | 控件/用例 | 状态 | 已审查证据/待检要点 |
|---|---|---|---|
| 01 | 新建按钮 | blocked | guard(create)，默认继承分类/场景；确认选中新条目 |
| 02 | Ctrl+N / Meta+N | blocked | preventDefault、repeat/对话框/菜单保护存在 |
| 03 | 空状态创建 | blocked | 使用 guard(create)；核对过滤上下文 |
| 04 | 搜索标题/内容 | blocked | query 180ms 防抖，核对列表/数量 |
| 05 | 搜索标签 | blocked | 真实后端 FTS 含 tags；共享 fixture 不实现 |
| 06 | 搜索清除按钮 | blocked | 非空时出现，setQuery("") |
| 07 | Ctrl+P 聚焦搜索 | blocked | focus/select；核对焦点和默认打印拦截 |
| 08 | 搜索无匹配 | blocked | 仅 query 分支有无结果文案 |
| 09 | 所有场景 | blocked | scene=""，复位请求参数 |
| 10 | 文本创作筛选 | blocked | scene=text；fixture 支持基本筛选 |
| 11 | 图片生成筛选 | blocked | scene=image；需合成图片条目 |
| 12 | 标签输入/清除 | blocked | tag 直接送 RPC；共享 fixture 忽略 tag |
| 13 | 标签 datalist 建议 | blocked | 仅当前页生成；完整库建议问题见上 |
| 14 | 分类过滤/再次点击取消 | blocked | toggle category，切换导航重置分类 |
| 15 | 搜索+场景+标签+分类组合 | blocked | 同一个 prompts.list 参数对象 |
| 16 | 全部导航 | blocked | archived=false，不含归档 |
| 17 | 我的收藏 | blocked | favorite=true，archived=false |
| 18 | 最近使用 | blocked | recent=true/sort=recent；fixture 不实现真实语义 |
| 19 | 归档箱 | blocked | archived=true，独立视图 |
| 20 | 卡片内容/分类/场景/收藏/标签/版本 | blocked | 标签最多3个；需核对长标题、溢出和焦点 |
| 21 | 卡片点击 / Enter / Space | blocked | 原生 button；openPrompt/touch |
| 22 | 右键打开提示词 | blocked | 目标卡片对象传入 openPrompt |
| 23 | 右键收藏/取消收藏 | blocked | revision + favorite；当前脏对象触发 guard |
| 24 | 右键创建副本 | blocked | duplicate 总是 guard；验证复制目标与选中条目 |
| 25 | 右键归档 | blocked | archive(close=true)；需要源视图移除 |
| 26 | 右键取消归档 | blocked | restore(close=true)；需要回归全部 |
| 27 | 右键删除：取消/确认 | blocked | 永久删除确认存在；仅删除目标对象 |
| 28 | Shift+F10 / ContextMenu、方向/Home/End/Enter/Escape | blocked | ContextMenu.tsx 实现键盘循环与焦点回归 |
| 29 | 菜单外点击/滚动/窗口尺寸/边缘定位 | blocked | 捕获外点击避免穿透；位置夹在视口4px内 |
| 30 | 分页前后/边界/过滤重置 | blocked | 每页50；末页删除陷阱 LIB-01 |
| 31 | 未保存：开其他卡片/新建/复制/归档/设置 | blocked | guard 使用 dirty ref；必须验证取消保留、确认执行 |
| 32 | 未保存：切导航/分类/筛选/同卡片/退出 | blocked | 导航不卸载编辑器；同卡片疑点；beforeunload/exit-requested 存在 |

## Fixture 限制

共享 `tests/qa/browser-fixture.js` 仅2条文本提示词，没有预置归档或图片提示词，recent/sort/tag/FTS 搜索语义不完整；touch 不更新 last_used_at；prompts.create 从第一条对象继承未显式覆盖字段，会模拟出业务后端不存在的 favorite/archived 继承。它能辅助检验按钮触发、菜单目标、请求参数与 UI 状态，但不能据此宣称原生列表、最近使用、标签搜索、排序、持久化或修订冲突通过。

真实后端 `crates/core/src/store.rs:202` 过滤 last_used_at 非空，`:225` 精确标签匹配，`:262` 最近使用排序。上述语义差异不列为产品缺陷。

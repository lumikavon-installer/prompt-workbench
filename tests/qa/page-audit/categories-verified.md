# 分类管理与分类菜单：有效 UI 补验

结论：当前 Prompt Workbench 页面完成 **35 项实际 UI 用例，34 passed、1 failed**；另列 **1 项 blocked**（真实 native/数据库持久化验收，fixture 无法覆盖）。发现 1 项 P2 键盘焦点缺陷：菜单进入重命名弹窗后取消或 Escape，焦点落到 body。其余分类新增、校验、改名、删除和菜单主要键盘操作通过。首轮静态报告的管理弹窗错误展示缺陷已实测修复。

## 环境与执行方式

- URL：`http://127.0.0.1:1435/`，标题 `Prompt Workbench · 提示词工作台`，页面有本项目管理分类入口、写作/产品分类和两条合成提示词。
- 独占会话：`page-cli-categories`。首命令严格使用 `agent-browser --session page-cli-categories --init-script tests/qa/browser-fixture.js open http://127.0.0.1:1435`，随后 `snapshot -i`；所有后续 CLI 命令均显式带相同 session。
- 使用 PowerShell + agent-browser CLI；没有加载 native 扩展，没有接管父会话、默认会话或其他页面。
- 首次 click 的 ref 未加引号，被 PowerShell 当作 splatting，CLI 返回 Missing arguments；仅恢复一次 snapshot，后续 ref 均加单引号，未再发生 CLI 故障或恢复循环。
- 每次 click/press 后刷新 snapshot；状态变化后读取新 refs。异步筛选初始 snapshot 尚有旧列表，后续稳定 snapshot 确认仅剩产品一条，没有把瞬时状态当作缺陷。
- 产品源码、共享 fixture、依赖均未修改；没有运行全量测试，没有停止 1435，没有访问其他项目、真实模型或凭据。
- 已执行 `agent-browser --session page-cli-categories close`，返回 `✓ Browser closed`。

## 逐项结果

计数单位是下表独立用例，不是 CLI 命令条数；重复复现不重复计数。C01–C35 均实际执行，C36 未执行。passed 表示当前真实 DOM 和合成 RPC 配合下的 UI 行为通过，不代表 native 业务已通过。

| ID | 用例 | 状态 | 实际操作与证据 |
|---|---|---|---|
| C01 | 管理分类入口 | passed | 点击管理分类，出现 `dialog 管理分类`、新增表单和写作/产品行 |
| C02 | 管理弹窗关闭按钮 | passed | 点击关闭，dialog 消失，工作区保留 |
| C03 | 管理弹窗 Escape 与焦点恢复 | passed | Escape 关闭后 `activeElement aria-label=管理分类` |
| C04 | 空字符串新增 | passed | 初始新增输入为空，添加 disabled；成功新增后恢复相同状态 |
| C05 | 纯空白新增与 Enter | passed | 填三个空格，添加 disabled；按 Enter 后分类不变，`categories.create` 调用数组仍为空 |
| C06 | 普通新增、trim、Enter 提交 | passed | 填 `  验收分类  ` 后 Enter；侧栏和行列表新增 `验收分类`，RPC 参数为 trim 后名称，输入清空 |
| C07 | 重复名称新增 | passed | 再添加 `验收分类`；成功清空输入，categories 仅一份该名称；UI-only 包装按 core INSERT OR IGNORE 规则去重 |
| C08 | 新增服务失败在弹窗内显示及重试 | passed | 单次注入 create reject，输入 `失败后重试`；alert 位于 dialog 内、可见且内容保留；再次点击添加成功且 alert 消失 |
| C09 | 超长中文新增失败 | passed | 填 67 个“长”（UTF-8 201 bytes）并添加；弹窗内 alert=`validation: Category too long`，输入仍保留 67 字；校验来自页面内合成 RPC |
| C10 | 行内改名未变化 | passed | 每个初始同名行的重命名按钮 disabled；成功改名后的新行同样 disabled |
| C11 | 行内改名纯空白 | passed | 验收分类行填三个空格，行重命名 disabled |
| C12 | 行内改名失败展示及重试 | passed | 填 `验收已改名`，单次 rename reject，完整 snapshot 显示管理分类内 alert，行值保留；再次点击成功 |
| C13 | 行内改名刷新 | passed | `验收分类` 从侧栏和管理行移除，新增 `验收已改名`，输入与新名称一致 |
| C14 | 管理删除打开确认与说明 | passed | 删除写作，管理弹窗关闭，出现 `删除分类「写作」？`；dialog 文本明确“分类下的提示词将保留并移至未分类。” |
| C15 | 管理删除取消 | passed | 点击取消，写作分类和写作提示词均保留，之后可重新进入管理 |
| C16 | 管理删除确认 | passed | 再次删除写作并确认，分类消失，写作提纲显示未分类 v2；fixture-two 仍在，category=''、revision=2 |
| C17 | 鼠标右键分类菜单 | passed | hover 产品后真实 mouse down/up right，出现筛选此分类/重命名/删除三个 menuitem，首项获得焦点 |
| C18 | 菜单筛选与 Enter | passed | 焦点置于筛选项后 Enter；稳定 snapshot 标题产品、仅产品评审提示词一条，菜单关闭 |
| C19 | Shift+F10 打开分类菜单 | passed | focus 产品按钮后 Shift+F10，出现三个菜单项，无鼠标依赖 |
| C20 | ArrowUp 向上循环 | passed | 首项 ArrowUp 后 `activeElement.textContent=删除` |
| C21 | ArrowDown 向下循环 | passed | 删除项 ArrowDown 后 `activeElement.textContent=筛选此分类`；再 ArrowDown 可进入重命名 |
| C22 | Home / End | passed | End 后焦点删除；Home 后焦点筛选此分类 |
| C23 | 菜单 Escape 与焦点恢复 | passed | Escape 后菜单消失，`activeElement.textContent=产品`，原分类按钮恢复焦点 |
| C24 | 菜单重命名取消的数据行为 | passed | 方向键+Enter 进入重命名，填产品取消改名，点击取消；分类仍为产品，未发送成功改名；焦点问题单列 C35 |
| C25 | 独立重命名空白/未变化 | passed | 初始产品同名禁用；填三个空格后重命名仍 disabled |
| C26 | 独立重命名失败在弹窗内显示 | passed | 填产品已改名，单次 rename reject；dialog 内 alert=`UI_ONLY_CATEGORY_SERVICE_ERROR`，输入仍为产品已改名 |
| C27 | 独立重命名确认及当前筛选更新 | passed | 再次点击重命名成功，弹窗关闭，侧栏/标题均为产品已改名，卡片同分类 v2，当前筛选继续有效 |
| C28 | 菜单删除取消 | passed | 进入删除产品已改名确认后取消；分类和提示词均保留；此路径焦点恢复到产品已改名按钮 |
| C29 | 菜单删除确认与筛选复位 | passed | 再进入菜单删除并确认；产品已改名消失，标题回全部提示词，两条卡片都在且均未分类；fixture-one revision=3 |
| C30 | Space 执行菜单项 | passed | Shift+F10 → End → Space，正确打开产品已改名删除确认 |
| C31 | Tab 退出菜单 | passed | 分类菜单打开后 Tab，snapshot 中 menuitem 全部消失 |
| C32 | 管理弹窗初始 Shift+Tab 与循环 | passed | 初始 dialog 焦点按 Shift+Tab，focus=最后一行删除分类失败后重试且 insideDialog=true；再 Tab 回关闭按钮 |
| C33 | 管理新增 busy 与重复 Enter | passed | 对下一次 create 合成延迟 10 秒，点击添加后 snapshot 显示所有表单、行输入与删除/改名按钮 disabled；Enter 后仍禁用；完成后仅一次等待测试 create，控件恢复、alert 清空 |
| C34 | 改为已有分类名的当前行为 | passed | 将验收已改名行改为失败后重试并提交；页面直接剩失败后重试/等待测试，无合并说明或确认。符合当前 core 合并行为；产品语义观察见 O1 |
| C35 | 菜单重命名弹窗关闭后焦点恢复 | failed | 产品菜单键盘进入重命名→取消后 focus 落 body，立即 Shift+F10 不出现菜单；另以验收已改名菜单→重命名→Escape 复现 `activeElement.tagName=BODY, isBody=true` |
| C36 | Native RPC / 数据库事务 / 重启持久化 | blocked | 共享 fixture 为内存数组；本次未接真实 Socket 或 Tauri native 服务，不能据 UI-only 结果作 native 验收 |

## 缺陷 D1：菜单进入重命名后关闭，焦点落到 body

严重程度建议 P2；真实 DOM 与键盘操作复现，不依赖合成 RPC 错误路径。

复现 A：

1. focus 侧栏产品按钮，按 Shift+F10。
2. ArrowDown 到重命名，Enter 打开弹窗。
3. 输入产品取消改名，点击取消。
4. eval `document.activeElement.textContent` 返回整页文本；紧接 Shift+F10 后 snapshot 没有菜单。

复现 B：

1. focus 侧栏验收已改名按钮，Shift+F10。
2. 点击重命名菜单项，snapshot 确认重命名弹窗。
3. 按 Escape，snapshot 确认弹窗消失。
4. eval 返回 `{tag:'BODY',label:null,isBody:true}`。

期望：取消或 Escape 后恢复到原分类按钮，用户可继续 Shift+F10 / Tab 操作。实际：body 获得焦点，分类上下文丢失。分类菜单本身 Escape 能恢复焦点，菜单进入删除确认再取消也能恢复，所以问题集中在重命名弹窗的焦点生命周期。

相关源码：`ui/src/ContextMenu.tsx` 清理时仅在焦点仍在菜单或 body 才恢复 origin；`ui/src/App.tsx` 的菜单 action 关闭菜单并打开含 autoFocus input 的重命名 Modal；`ui/src/components.tsx` 的 Modal effect 记录当前 activeElement，关闭时仅尝试恢复仍连接的 prior，否则仅尝试另一个 dialog。菜单项或弹窗自身输入卸载后，原分类按钮没有可靠保留的返回目标。具体修复需给弹窗传入/保存菜单 origin，并在取消/关闭时恢复；本轮产品源码只读，未修复。

## O1：重命名为已有分类会直接合并

本次 C34 实际看到了旧分类消失、目标分类保留、没有额外确认的 UI。`crates/core/src/lib.rs` 当前实现对目标 INSERT OR IGNORE、迁移提示词、删除旧分类，UI 的“重命名”直接映射该操作。由于当前产品要求未明确是否应告知合并，这里不再计一个 failed。验收使用空分类进行此操作，未实际验证包含提示词的合并或 native 事务。

重复“新增”同名则是幂等成功，输入清空、无重复行，没有错误提示；不能把这项解释为重复名必须报错。

## 已修复项与截图

首轮 `categories.md` 的 D1（新增及行内改名错误只在背景工作区）已在有效页面实测修复：新增失败、行改名失败均在管理弹窗内渲染 role=alert；独立重命名的错误也在自己的弹窗内。输入保留，可以重试。

截图：`tests/qa/page-audit/categories-verified.png`，1258×566。截图拍摄在新增合成服务失败后，可直接看到管理弹窗顶部错误条、保留的“失败后重试”输入、分类行与添加按钮；已通过 read 实际查看，没有遮挡或裁切错误条。

PowerShell `Get-Item tests/qa/page-audit/categories-verified.png | Select-Object FullName,Length` 返回：

- FullName：`D:\Desktop\prompt-workbench\tests\qa\page-audit\categories-verified.png`
- Length：**102554 bytes**

CLI 截图没有 native wrapper artifactVerification；以文件长度和 read 可解码图片作为落盘证据。

## Fixture 限制与注入说明

共享 `tests/qa/browser-fixture.js` 未改动。只在本独占页面 eval 包装 `window.__TAURI_INTERNALS__.invoke`：

- 对 categories.create/rename 的目标名称 trim，空白拒绝，UTF-8 超过 200 bytes 拒绝，依据 `crates/core/src/lib.rs` 的 required/trim/len 规则。
- create 已存在名称直接返回成功且不 push；rename 到已有名称调用原有内存迁移后去重，模拟 core 的 INSERT OR IGNORE 结果。
- `window.__CATEGORY_QA__.failNext` 对指定类别 mutation 一次 reject，错误固定为 `UI_ONLY_CATEGORY_SERVICE_ERROR`，用于检查 UI error 和重试。
- `delayNext=10000` 为一次请求延迟，用于观察管理弹窗禁用与重复 Enter 防重。
- 合成 RPC 不调用网络，不写真实数据库。校验、去重、迁移和 revision 结果均是 UI-only；没有验证 native 错误文本本地化、数据库事务、版本快照、持久化、真实 Socket 或模型。
- 没有将 fixture 缺方法、语义缺失当作产品 bug。长分类边缘布局、多分辨率以及物理 ContextMenu 键没有扩展为已通过项；已实际覆盖指定的 Shift+F10 和当前视口菜单。

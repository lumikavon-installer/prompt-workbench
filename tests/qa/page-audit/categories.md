# 分类管理与分类菜单独立 UI 验收

结论：UI 验收被页面身份不匹配阻塞，不能判定通过。实际完成 2 项环境诊断；分类控件用例实际执行 0 项，计划 26 项均 blocked。源码审查发现 1 项确定的错误展示缺陷（覆盖新增及行内改名两个入口），另有 1 项静默合并行为待产品确认。未修改产品源码、共享 fixture、依赖或包文件。

## 会话与环境证据

- 仅使用显式独立原生浏览器 session `qa-categories`。首次按要求加载 `tests/qa/browser-fixture.js` 并打开 `http://127.0.0.1:1420`。
- 初次 snapshot：标题 `AI Quick Launcher`，页面显示“无法连接桌面服务 / Cannot read properties of undefined (reading 'settings')”，`window.__UI_FIXTURE__.calls=[]`。
- 主 Agent 指示改用 `http://127.0.0.1:1421` 后，关闭自己的会话，再以相同 init-script 创建 qa-categories 并打开 1421。snapshot 仍为相同错误界面。
- 在 1421 当前页通过原生 browser eval 只读 fetch `/src/App.tsx`，响应包含 `RefreshRuntime.getRefreshReg("D:/Desktop/quick-launcher/frontend/src/App.tsx")`；`/src/main.tsx` 响应的 `fileName` 为 `D:/Desktop/quick-launcher/frontend/src/main.tsx`。本地工作目录源码为 `D:/Desktop/prompt-workbench/ui/src/App.tsx`，其根组件为 `<I18nProvider><Workbench /></I18nProvider>`，与实际页面不一致。
- 未点击错误项目中的任何业务控件，未扫描端口，未使用默认或其他浏览器 session。已向主 Agent 连续报告真实 served 源码证据，等待本项目可验证地址。
- 阻塞截图：`tests/qa/page-audit/categories.png`。这是错误目标页面的环境证据，不是分类 UI 截图。原生结果 `artifactVerification.verified=true`、verifiedCount=1、missingCount=0、pendingCount=0、unverifiedCount=0，9779 bytes，1258×622。
- 当前工具目录发现无 hashline read/edit 工具，因此文件审查使用现有 read 工具；没有编辑现有文件。

## 逐控件与键盘用例

全部分类用例共同阻塞证据为上面的页面身份不匹配（E1）。不把模拟初始化失败当作原生产品缺陷。

| ID | 控件/场景 | 状态 | 实际/证据 |
|---|---|---|---|
| C01 | 管理分类入口打开弹窗 | blocked | E1，实际页面没有本项目入口 |
| C02 | 弹窗关闭按钮 | blocked | E1 |
| C03 | Escape 关闭管理弹窗并恢复焦点 | blocked | E1 |
| C04 | 新增普通分类，列表刷新、输入清空 | blocked | E1 |
| C05 | 空字符串新增，required 阻止提交 | blocked | E1，仅源码可见 required |
| C06 | 纯空白新增，错误在弹窗内可见 | blocked | E1；静态发现 D1 |
| C07 | 重复分类名新增，无重复项及明确反馈 | blocked | E1；共享 fixture 不实现原生去重 |
| C08 | 超长中文分类名新增，错误可读 | blocked | E1；core 限制为 UTF-8 200 bytes |
| C09 | Enter 提交新增表单 | blocked | E1 |
| C10 | 管理列表行内改名成功 | blocked | E1 |
| C11 | 行内改名为空白，按钮禁用 | blocked | E1；源码 disabled 检查 trim |
| C12 | 行内改名未变化，按钮禁用 | blocked | E1；源码 disabled 检查原值 |
| C13 | 行内改名后端失败，弹窗内错误可见 | blocked | E1；静态发现 D1 |
| C14 | 改为已有分类名，是否告知合并 | blocked | E1；静态观察 O1 |
| C15 | 管理弹窗删除按钮打开确认及说明 | blocked | E1 |
| C16 | 删除取消，分类及提示词保持 | blocked | E1 |
| C17 | 删除确认，提示词保留移至未分类 | blocked | E1；不能以 fixture 移动替代原生验收 |
| C18 | 分类鼠标右键打开三个菜单项 | blocked | E1 |
| C19 | 右键筛选此分类，视图及提示词一致 | blocked | E1 |
| C20 | 右键重命名，取消/确认及焦点恢复 | blocked | E1 |
| C21 | 右键重命名后端失败，弹窗内错误 | blocked | E1；源码单独 renameError 内联展示 |
| C22 | 右键删除，取消及确认 | blocked | E1 |
| C23 | Shift+F10 / ContextMenu 键打开当前分类菜单 | blocked | E1；源码 menuKey 已覆盖两个键 |
| C24 | ArrowDown/ArrowUp 循环、Home/End 定位 | blocked | E1；源码 ContextMenu.key 已覆盖 |
| C25 | Enter/Space 执行焦点菜单项；Escape 关闭并恢复焦点 | blocked | E1；源码实现不等于实测通过 |
| C26 | Tab 退出、弹窗焦点循环、长分类名与菜单边界/遮挡检查 | blocked | E1；无本项目画面可作视觉判断 |

## 源码确定缺陷 D1：管理分类错误在弹窗外展示

严重度：P2。证据等级：源码确定，浏览器复现被环境阻塞；不能标为 UI 实测 failed。

复现路径 A：打开管理分类 → 新分类名填入三个空格 → 点击添加。HTML required 不会拒绝空白字符串，`App.tsx:656` 直接发送 categoryName；`crates/core/src/lib.rs:75` 的 required 使用 `s.trim().is_empty()` 拒绝，或输入超过 200 UTF-8 bytes 触发 `lib.rs:244` 错误。`App.tsx:660` catch 只 setError。

复现路径 B：管理分类中把现有分类名改为超过 200 UTF-8 bytes 的值并点击行内重命名。`CategoryRow` 的 onRename 进入 `changeCategory`，弹窗内行改名时 rename 状态为空，`App.tsx:261-262` 走全局 setError。

期望：错误信息在当前管理弹窗内可见，读屏可收到 role=alert，输入内容保留并可修正。

实际源码行为：全局 error 只在 `App.tsx:461` 的背景工作区渲染；`App.tsx:650-692` 管理弹窗没有任何错误区域。`styles.css:793` 的全屏 `.modal-backdrop` 以 z-index:50 叠在工作区上并应用 blur(3px)，可使背景错误被覆盖/模糊；aria-modal 弹窗内的用户无法从当前表单获得错误原因。右键独立重命名在 `App.tsx:612` 已使用 renameError 内联显示，两个入口体验不一致。

建议：给管理分类维护独立 categoryError，在弹窗内以 role=alert 展示，新增及行内改名失败均写到该状态；添加前 trim 并拒绝纯空白，输入变更时清错。验证超长名称、空白及服务失败三个错误路径。

## 静态观察 O1：重命名为已有分类会静默合并

严重度建议 P2，是否属于缺陷需确认期望。当前原生实现明确如此，不是共享 fixture 的重复项行为。

步骤：已有“写作”“产品”，将“写作”重命名为“产品”。`App.tsx:615` 及 `App.tsx:681` 未检查目标分类是否已存在。`crates/core/src/lib.rs:259-288` 对目标 INSERT OR IGNORE，迁移旧分类下全部提示词并递增 revision，随后 DELETE 旧分类。UI 只称“重命名”，没有告知合并效果和确认。

建议：若产品要求分类名唯一，前后端拒绝重复名并在弹窗内解释；若允许合并，明确显示“合并分类”和受影响提示词数，确认后执行。分类新增重复名则 core `INSERT OR IGNORE` 幂等返回成功；不能拿共享 fixture 直接 push 的结果断言原生会出现重复分类。

## Fixture 与覆盖限制

共享 fixture 是合成数组 RPC，不读写本地数据库、不代表 Tauri 命令、数据库事务或持久化通过。共享版本 categories.create 直接 push、rename 只替换数组索引，不包含 core required/trim/UTF-8 200 bytes/目标去重规则，因此原样不能用于验证空白、重复、合并错误。

已创建仅本会话可用的 `tests/qa/page-audit/categories-fixture.js`，复制共享 fixture 并用 invoke 包装补齐核心校验、trim 及去重；尚未在有效本项目页面使用，不能据此报告通过。该文件没有修改共享 fixture、应用源码或依赖。

没有运行模型请求、读取密钥、修改 OS 开机启动，也未运行整个测试套件。编译和原生 release 验证由主 Agent 负责。本报告不包含编译成功或原生业务通过声明。

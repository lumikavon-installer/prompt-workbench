# 编辑提示词与正文优化：独立 UI 验收（阻塞）

结论：未到达当前项目目标页面，不能宣布 UI 通过。实际完成产品交互用例 **0**；计划逐控件用例 **28**，均 blocked；确认的真实产品缺陷 **0**。已完成目标源码及依赖的只读审查，但源码审查不计作浏览器通过。

## 环境与可复现阻塞

- 工作目录：`D:/Desktop/prompt-workbench`。
- 仅使用显式原生浏览器 session `qa-editor`。首次按指定参数加载 `tests/qa/browser-fixture.js` 并 open `http://127.0.0.1:1420`，随后 snapshot -i。
- 初始页面标题 `AI Quick Launcher`；控件只有错误提示、重试和隐藏窗口。错误 `Cannot read properties of undefined (reading 'settings')`。fixture 存在但 calls=[]。
- 主 Agent 指定迁移到 `http://127.0.0.1:1421` 后，执行 open、snapshot，以及 close 自己会话后带 init-script 重新 open。仍显示同一其他项目。
- 浏览器 DOM 证据：`document.querySelector('style[data-vite-dev-id]').getAttribute('data-vite-dev-id')` 返回 `D:/Desktop/quick-launcher/frontend/src/styles.css`。
- 原生 `read http://127.0.0.1:1421/src/main.tsx` 返回转换源码，含 `fileName: "D:/Desktop/quick-launcher/frontend/src/main.tsx"` 和 `import App from "/src/App.tsx"`；本仓库 main.tsx 是命名导入 `{ App }`。因此无法把该页错误归因于本仓库。
- 后续扩展多次报告：`A daemon for session 'qa-editor' started concurrently with different daemon configuration`，并出现页面自行变为 about:blank、active page unverified。未操作其他 session，未操作错误页面任何业务控件。
- 阻塞级别：**环境阻塞，非产品缺陷**。建议主 Agent 检查原生浏览器实际运行环境的 localhost 路由与开发服务进程/工作目录，再在确认正确的工作台页面后重新验收。

## 截图证据与限制

按要求保存 `tests/qa/page-audit/editor.png`。首次截图 native `artifactVerification.verified=true`，verifiedCount=1，missingCount=0、pendingCount=0、unverifiedCount=0，文件3357 bytes；但该次 capture geometry 的 url=about:blank，故它只证明会话漂移时的空白页，**不能证明目标页或错误页面外观**。尝试重新截图错误页面时被 active page unverified 和 daemon concurrent configuration 阻断，没有覆盖已验证的空白证据。不可将该截图作为产品视觉验收通过证据。

## 逐控件用例

所有用例共同证据为上述错误服务入口；没有到达目标控件，所以不填写虚构实际结果。

| # | 控件/用例 | 状态 | 源码位置及审查/待验证内容 |
|---|---|---|---|
| 1 | 标题输入与中文编辑 | blocked | Editor.tsx title-input；受控 draft.title |
| 2 | 空白标题禁止保存 | blocked | Editor.tsx 保存 disabled 检查 trim；尚未操作 |
| 3 | 描述输入 | blocked | Editor.tsx description-input；受控 draft.description |
| 4 | 分类切换与未分类 | blocked | Editor.tsx metadata-grid/select；待核对保存结果 |
| 5 | 文本/图片场景切换 | blocked | Editor.tsx scene select 与标题 pill |
| 6 | 中英文逗号标签、空格、空项 | blocked | Editor.tsx parseTags 支持 [,，]、trim/filter |
| 7 | Monaco 初始正文加载 | blocked | PromptBodyEditor.tsx 动态 import/createModel |
| 8 | 正文真实键盘输入与中文字符 | blocked | PromptBodyEditor.tsx onDidChangeModelContent；未验证 IME |
| 9 | Enter 换行、长文自动换行、滚动 | blocked | wordWrap:on，scrollBeyondLastLine:false |
| 10 | Ctrl+F 查找及关闭查找 | blocked | monaco.ts 导入 findController |
| 11 | 正文复制及成功反馈 | blocked | Editor.tsx CopyButton clipboard.writeText |
| 12 | 复制权限失败反馈 | blocked | CopyButton catch；未人工制造权限状态 |
| 13 | 字符计数随正文更新 | blocked | Editor.tsx draft.body.length |
| 14 | 保存按钮、dirty 状态与 revision 更新 | blocked | Editor.tsx save/task；App.tsx saved |
| 15 | 普通输入焦点 Ctrl+S | blocked | Editor.tsx window keydown 检查 dirty/busy/title/composition/dialog |
| 16 | Monaco 焦点 Ctrl+S | blocked | PromptBodyEditor.tsx addCommand；调用 latest.onSave |
| 17 | 收藏/取消收藏与 dirty guard | blocked | Editor.tsx onAction；App.tsx guard/mutate |
| 18 | 创建副本与 dirty guard | blocked | Editor.tsx prompts.duplicate；待核对副本独立性 |
| 19 | 归档/取消归档与 dirty guard | blocked | Editor.tsx archive/restore(close=true) |
| 20 | 删除取消、永久删除确认 | blocked | App.tsx deletePrompt/Confirm；未执行删除 |
| 21 | 切换条目 dirty guard 取消/放弃 | blocked | App.tsx openPrompt/guard |
| 22 | 设置/新建入口 dirty guard | blocked | App.tsx guard；待键盘 Ctrl+N 对照 |
| 23 | 空正文禁用优化 | blocked | PromptOptimizer.tsx !body.trim() |
| 24 | 优化读取配置失败/不完整 | blocked | ProviderConsent.tsx provider.get catch/验证 |
| 25 | 优化确认未勾选禁用、取消/Escape | blocked | ProviderConsent.tsx accepted；Modal Escape |
| 26 | 仅合成优化响应的失败/有效结果预览 | blocked | PromptOptimizer.tsx original/prompt 验证；未触发任何模型调用 |
| 27 | 预览取消、采纳、撤销及不自动保存 | blocked | onApply 更新 draft；Monaco executeEdits + undo stops |
| 28 | 优化生成期间正文变化、预览采纳禁用；弹窗键盘焦点 | blocked | stale 校验和 Modal Tab trap；无浏览器复现结论 |

## 源码审查范围与结果

只读审查：`ui/src/Editor.tsx`、`PromptBodyEditor.tsx`、`PromptOptimizer.tsx`；补充 `App.tsx`、`ProviderConsent.tsx`、`components.tsx`、`api.ts`、`i18n.tsx`、`main.tsx`、`monaco.ts`、相关 CSS 和 shared fixture。

未发现能够在本次条件下给出真实页面复现的产品缺陷。诸如 Monaco 快捷键、弹窗焦点、保存并发合并、优化预览可撤销，都仍需真实控件交互验证；单有实现不能判定通过。

## fixture 与安全边界

共享 fixture 未修改、未创建产品改动、未安装依赖、未重跑测试套件。未读取密钥，未触发真实模型 RPC 或外网模型请求，未修改系统启动设置。未将合成存储/模型结果当作原生业务验收。发现服务不属于本项目后只读取页面身份信息并向主 Agent 报告。

本子任务没有可用的 hashline read/edit 工具（工具发现仅返回普通 read），故采用现有 read 完成只读审查；没有编辑任何既存文件，本报告为新文件。

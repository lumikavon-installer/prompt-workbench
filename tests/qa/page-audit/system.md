# 设置：本地服务 独立验收报告

结论：**UI 验收受环境阻塞，不能判为通过。** 实际产品 UI 用例执行 0 项；计划逐控件用例 14 项，14 blocked，0 passed，0 failed。完成只读源码审查，发现 2 项 P2 确定的实现缺陷，但浏览器复现尚未执行；不能写为浏览器失败。

## 环境和证据

- 项目：D:/Desktop/prompt-workbench；只使用显式独立浏览器会话 qa-system。
- 初始按要求加载 tests/qa/browser-fixture.js，open http://127.0.0.1:1420，然后 snapshot -i。
- 1420 返回 AI Quick Launcher，“无法连接桌面服务”，fixture calls=[]。只读读取该页面加载的 /src/App.tsx，Vite getRefreshReg 指向 D:/Desktop/quick-launcher/frontend/src/App.tsx，证实地址对应另一项目。未将其错误列为本项目缺陷。
- 主 Agent 指定 1421 后 open/snapshot，仍为同一错误项目；/src/App.tsx 同样指向 quick-launcher。之后主 Agent 确认 1421 也被其他项目占用，要求停止重试，等待经源码确认的 16371。未扫描其他端口，未使用默认或其他浏览器会话。
- system.png 是 **地址阻塞证据，非本地服务页面截图**。artifactVerification verified=true、verifiedCount=1、missingCount=0、pendingCount=0、unverifiedCount=0；9779 bytes，1258×622。
- 未运行全套测试、未安装依赖、未修改产品或共享 fixture、未触发真实模型/开机启动/密钥读取。
- 环境未提供 hashline 工具；工具发现只返回 read。源码读取使用现有 read；唯一新增脚本为 system-fixture.js。

## 逐控件验收表

以下表中源码结论不等于浏览器 passed；所有 UI 操作均因未能到达本项目页面而 blocked。

| # | 控件/场景 | 状态 | 源码证据与待执行断言 |
|---|---|---|---|
| 1 | 本地服务 tab 入口/标题说明 | blocked | SettingsPanel.tsx:78-96、196-198；tab/tabpanel 关联及隐藏/inert 已实现，待点击确认 |
| 2 | 版本字段 | blocked | SystemPanel.tsx:41-42，后端 crates/transport/src/lib.rs:241-244 返回 version；待核对可见值 |
| 3 | 数据目录 | blocked | SystemPanel.tsx:43-44；后端返回 dataDirectory；待核对长路径展示与选择复制 |
| 4 | Socket 路径与 fallback | blocked | SystemPanel.tsx:45-46，status.path 优先，info.socket 回退 |
| 5 | 运行/停止状态 | blocked | SystemPanel.tsx:47-51；src-tauri/src/main.rs:51-54 的 running/error/path 契约一致 |
| 6 | 停止按钮正常流程 | blocked | SystemPanel.tsx:55-74；待断言仅调用 socket.stop、状态切换与刷新 |
| 7 | 启动按钮正常流程 | blocked | 同上；待断言仅调用 socket.start、切换 Running |
| 8 | 刷新正常流程/重复点击 | blocked | SystemPanel.tsx:10-23、76；确定静态缺陷 SYS-01 |
| 9 | 启动/停止 pending busy 与重复点击 | blocked | setBusy(true) 和两按钮 disabled 已有；待延迟 fixture 验证只发一个变更请求 |
| 10 | 首次加载失败→刷新恢复 | blocked | load catch 设置 error；无 status 时变更按钮禁用，刷新保留；待执行 |
| 11 | socket.status.error 显示 | blocked | errorText(status.error) 拼接在状态后；待注入结构化错误检验实际可见文案 |
| 12 | 变更 RPC 失败与恢复/成功后读取失败 | blocked | catch+finally 存在；成功后读取失败存在确定静态缺陷 SYS-02 |
| 13 | 中文/英文、320px 窄屏长路径 | blocked | messages.ts:57、60 含翻译；styles.css:1129 与 settings-tabs.css:28-30 overflow-wrap:anywhere；按钮 flex-wrap；待实际测量溢出、截图 |
| 14 | 键盘/可访问性 | blocked | 原生 button、error role=alert；SettingsPanel tab ArrowLeft/Right/Home/End；components.tsx 模态焦点环/Escape；待真实按键、焦点与可达性检查 |

## 静态确定缺陷

### SYS-01 · P2 · 刷新没有 busy 或请求顺序保护，旧返回可覆盖最新状态

位置：ui/src/SystemPanel.tsx:10-23、76。

可复现步骤（待正确入口执行）：

1. 初始服务 Running。
2. 令第一轮 socket.status 返回延迟的 running:true，点击刷新。
3. 令第二轮返回 running:false，再点击刷新；第二轮先结束。
4. 释放第一轮旧响应。

期望：刷新中禁止重复刷新/变更，或只有最新请求可提交状态；旧响应不能将 Stopped 改回 Running。

源码实际：load 不设置 busy；刷新按钮 disabled 仅看变更操作的 busy；各轮 load 都无条件 setInfo/setStatus。旧请求最终可以覆盖新请求，也可以在停止/启动之后覆盖新状态。影响真实产品：服务状态及变更动作标签错误，用户可能重复发出无效操作。后端状态读取与 system.info 的异步返回存在调度差异，无需依赖 fixture 缺陷即可形成该竞态。

建议：为加载增加独立 busy/ref 锁与请求序号；仅最新一轮提交，服务变更开始时使已有读取失效；明确 aria-busy/加载反馈。

### SYS-02 · P2 · 服务操作成功后读取失败，页面保留旧状态/旧动作

位置：ui/src/SystemPanel.tsx:19-23、61-68；后端 src-tauri/src/main.rs:56-94。

可复现步骤（待正确入口执行）：

1. 初始 Running。
2. socket.stop 成功返回 {running:false}。
3. 随后的 system.info 或 socket.status 拒绝。
4. 查看连接状态与变更按钮；再恢复 RPC 后点击刷新。

期望：立即采用操作返回的 running，或标记状态待确认并禁用不可靠变更动作；刷新失败可以重试。

源码实际：变更响应被忽略；load 内部 catch 吞掉失败并保留旧 status，finally 解 busy，继续显示 Running 和“停止本地服务”。启动成功后失败同理会显示 Stopped/“启动本地服务”。虽有错误提示，但用户无法判断服务操作是否已生效。建议采用变更返回状态，并对读取失败标记未知/陈旧；始终保留可用刷新入口。

## Fixture 限制与复现控制

新增 tests/qa/page-audit/system-fixture.js 是共享 fixture 的独立副本加会话专用 wrapper，未修改共享文件。

暴露 window.__SYSTEM_QA__：running/path/directory/statusError、calls、fail、queue、pending；enqueue(method,{hold:true,value:...}) 延迟一个响应，release(index) 释放；fail['socket.status']='UI_FIXTURE_READ_FAILURE' 模拟读取失败。

该 fixture 尚未在正确产品入口执行；它只证明 UI 在合成响应下的行为，不能证明原生 Socket、数据持久化或本机服务启动停止可用。模型与系统设置不在本报告执行范围。

## 后续要求

提供经页面源码核实的本项目入口后，在 qa-system 重新加载该独立 fixture，实际执行上表并重新截图。当前报告不能用作独立 UI 验收通过证据。

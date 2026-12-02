# 设置：本地服务 · 实际 UI 补验

结论：实际执行 **20 项，19 passed、1 failed、0 blocked**。本地服务的展示、启停、刷新、busy 互斥、失败恢复，以及中英文窄屏长路径展示通过；发现一项 P3 键盘焦点丢失问题。此结论为 **UI-only 验收**，不代表原生 Socket 或真实服务的验收。

## 环境与操作边界

- 项目：`D:/Desktop/prompt-workbench`，URL：`http://127.0.0.1:1435/`。页面标题为 Prompt Workbench，实际显示本项目提示词与设置弹窗。
- 只通过 PowerShell 执行 agent-browser CLI；固定独占会话 `page-cli-system`，没有加载 native 扩展，也没有使用默认或 qa-* 会话。
- 首命令：`agent-browser --session page-cli-system --init-script tests/qa/browser-fixture.js open http://127.0.0.1:1435`；随后执行同会话 `snapshot -i`。
- 读取当前 `ui/src/SystemPanel.tsx`、`SettingsPanel.tsx`、`api.ts` 及首轮报告。产品源码和共享 fixture 均未改动；未运行全量测试、修改依赖、停止 1435 或访问其他项目。
- 每次实际 click/press 后刷新 snapshot，再读取 DOM 或调用记录。重复点击通过页面内对已禁用按钮调用 `.click()` 验证，避免 CLI 等待 disabled 控件超时；首个操作使用真实 CLI click。
- 操作记录来自本次 CLI 输出和 DOM eval；`snapshot -i` 不展示所有静态字段，因此字段断言还使用完整 snapshot 与 `.system-info` 的实际文本。
- 工具操作错误：最初 PowerShell 未加引号的 `@e4` 被解析掉，未触发产品点击；后续重开弹窗时一次误用旧 ref `e46`，CLI 返回 Unknown ref。均由紧随的 snapshot 核对当前页面，随后使用当前 ref；未循环重启或接管会话。两项不计为产品失败。
- 最终执行 `agent-browser --session page-cli-system close`，返回 `Browser closed`。

## 逐项实际结果

| # | 控件 / 场景 | 状态 | 实际操作及观察 |
|---|---|---|---|
| 1 | 设置 → 本地服务入口、标题说明 | passed | 点击设置、点击本地服务 tab；selected/tabpanel 关联正确，可见“本地服务与存储”和本地 Socket 说明。关闭后重开也正常。 |
| 2 | 版本 | passed | 刷新后 DOM 显示 `0.1.0-UI-FIXTURE`，与注入返回一致。 |
| 3 | 数据目录 | passed | 显示 `fixture-only/data`，后续更换为 269 字符长路径并成功更新。 |
| 4 | Socket 路径优先级和 fallback | passed | 初始显示 status.path 的 `fixture-only/prompt.sock`；将 path 置空并点击刷新后，显示 info.socket 的 `fixture-only/fallback.sock`。 |
| 5 | 运行 / 停止状态 | passed | 停止后显示“已停止”，启动后显示“运行中”；英文分别为 Stopped / Running。 |
| 6 | 停止按钮 | passed | 点击停止，调用顺序为 `socket.stop → system.info + socket.status`；按钮切换为启动。 |
| 7 | 启动按钮 | passed | 点击启动，调用顺序为 `socket.start → system.info + socket.status`；按钮切换为停止。 |
| 8 | 刷新按钮 | passed | 点击刷新仅调用 `system.info` 与 `socket.status`，字段更新，不调用启停 RPC。 |
| 9 | 刷新 pending / 重复点击 | passed | hold socket.status 后点击刷新，两按钮 disabled；对两按钮各尝试两次 DOM click，调用记录仍只有一次 system.info、一次 socket.status，pending=1；释放后恢复可用。 |
| 10 | 停止 pending / 重复点击 | passed | hold socket.stop 后点击停止，两按钮 disabled；重复 DOM click 无新增调用，记录仅 `[socket.stop]`；释放后读取状态、显示已停止。 |
| 11 | 启动 pending / 重复点击 | passed | hold socket.start 后点击启动，两按钮 disabled；重复 DOM click 无新增调用，记录仅 `[socket.start]`；释放后显示运行中。 |
| 12 | 启动 RPC 失败及恢复 | passed | 注入 `UI_ONLY_START_FAILURE` 后实际点击启动；role=alert 显示错误，状态为 `—`，启停禁用、刷新可用。清除失败后点击刷新恢复已停止，可再次启动。 |
| 13 | 停止 RPC 失败及恢复 | passed | 注入 `UI_ONLY_STOP_FAILURE` 后点击停止；错误可见、状态为 `—`、启停禁用、刷新可用。清除故障并完成后续刷新后恢复运行中。 |
| 14 | 停止成功但状态读取失败 | passed | 让 socket.stop 成功、socket.status 拒绝；合成状态 running=false，页面显示 `UI_ONLY_STATUS_FAILURE` 与未知状态 `—`，启停禁用，未错误保留“运行中”；清除失败后刷新恢复。 |
| 15 | system.info 单独读取失败 | passed | 仅 info 拒绝，status 成功；显示 `UI_ONLY_INFO_FAILURE`，保留已加载版本/目录并使用本次返回的已停止状态，启停仍可用；清除失败后刷新，错误消失。 |
| 16 | 首次加载双失败 → 刷新恢复 | passed | 关闭设置、使 info/status 同时拒绝、重开并进入本地服务；无信息列表，alert 合并显示 `UI_ONLY_INITIAL_INFO · UI_ONLY_INITIAL_STATUS`；启停禁用、刷新可用。清除故障后点击当前刷新按钮，信息列表、运行状态恢复，alert 消失。 |
| 17 | 结构化状态错误 | passed | status.error 注入 `{code:'E_UI_SOCKET',message:'UI-only socket diagnostic'}`；完整 snapshot 显示“运行中 · E_UI_SOCKET: UI-only socket diagnostic”。清除后刷新恢复正常。 |
| 18 | 中文、320×740、长路径换行 | passed | 269 字符目录 / 210 字符 Socket 路径；弹窗 clientWidth=scrollWidth=294，面板均为258，dd 均为165；两个路径高度218/178px，确实换为多行，没有横向溢出。截图人工查看无路径遮盖。 |
| 19 | 英文、320×740、长路径换行 | passed | 通过语言下拉实际切换 English；标题、说明、Version、Data directory、Socket path、Connection status、启停/刷新按钮均为英文。弹窗294/294、面板258/258，路径165/165，多行高度与中文相同。长内容可在弹窗内纵向滚动，英文 tab 会分行。 |
| 20 | 键盘进入并执行启停、操作后焦点保留 | failed | 从本地服务 tab 按 Tab 到 tabpanel、再 Tab 到 Stop local service；Enter 成功停止，但操作完成后 activeElement 为 BODY。再次 focus 启动按钮并按 Enter，启动成功后同样为 BODY。操作有效，但未保留或恢复焦点，详见 SYS-VER-01。 |

上述是 20 个实际 UI 场景的计数，并非将每条 CLI 命令计为一个用例。原生服务、真实 Socket、模型和真实持久化未作为本轮 UI 用例执行，不计入 blocked。

## 缺陷

### SYS-VER-01 · P3 · 启停操作结束后键盘焦点丢失

- 相关位置：`ui/src/SystemPanel.tsx` 的 `load` 设置 busy，以及两个使用 `disabled={busy ...}` 的按钮。
- 实际复现：本地服务 tab → Tab → tabpanel → Tab → Stop local service → Enter；状态变为 Stopped，随后 `document.activeElement.tagName === 'BODY'`。再聚焦 Start local service 并按 Enter，状态变为 Running，焦点再次为 BODY。
- 期望：操作完成后焦点仍在发起操作的按钮，或恢复到本地服务区域内稳定、合理的位置。
- 影响：纯键盘用户失去当前位置和焦点指示，需要重新定位控件。此次未继续断言后续 Tab 会落到哪个控件，因此不将其扩大为模态焦点逃逸问题。
- 原因判断：正在聚焦的原生按钮在请求期间 disabled，浏览器移走焦点，完成后组件未恢复。合成 RPC 只控制返回与 pending，没有操作 DOM 焦点；属于实际产品 UI 行为。
- 建议：仅在焦点因本次操作禁用而丢失、且用户未主动移动焦点时恢复发起按钮，避免抢夺用户已移动的焦点。本轮按要求未修改源码。

## 首轮问题的补验结论

- 原 SYS-01：当前刷新会设置 busy，并具有 ref 锁和序号保护。实际 hold 刷新、重复点击验证通过，未再出现并行重复请求。
- 原 SYS-02：停止成功但 socket.status 失败时，当前 UI 明确显示未知状态并禁止不可靠启停；info 单独失败时可显示有效的新 status。两种实际失败场景通过，不再沿用旧静态报告的缺陷结论。

## Fixture 限制与合成注入

共享 browser-fixture 原本没有 socket.start/stop 的状态变更实现；没有将该缺方法视为产品 bug。在自己页面用 eval 安装了仅拦截 `system.info / socket.status / socket.start / socket.stop` 的 wrapper，其余请求委托原 fixture。

页面内 `window.__SYSTEM_QA__` 包含 `running/path/directory/statusError/calls/fail/queue/pending`。返回契约依据当前源码：info 返回 `{version,dataDirectory,socket}`；status 返回 `{running,path,error}`；start/stop 返回 `{running}` 并更新内存状态。`fail[method]` 抛出指定 Error；`enqueue(method,{hold:true,value:...})` 暂停一个响应，`release()` 释放；正常刷新和启停均由实际控件发起。

busy 用例的 hold 变更响应配套设置合成 running，确保释放后 status 与变更结果一致。所有值均为 fixture-only，无真实文件读写、Socket 启停、外网、模型调用或凭据访问。UI 中版本也为合成值，不是对安装包真实版本的证明。无 native 扩展或 wrapper artifactVerification，因此采用 Get-Item 校验图片落盘。

## 截图证据

均由当前独占 CLI 会话实际 screenshot 生成，并已用 read 打开检查：

| 文件 | 尺寸 | Get-Item Length |
|---|---|---:|
| `system-verified.png` | 1100×850 | 99362 bytes |
| `system-verified-zh-narrow.png` | 320×740 | 40463 bytes |
| `system-verified-en-narrow.png` | 320×740 | 39906 bytes |

主截图展示中文本地服务页、长目录和 Socket 路径、运行状态、停止及刷新按钮。窄屏截图展示中英文字段和长路径换行；由于内容较长，下方状态与按钮需纵向滚动，不能仅凭窄屏截图断言完整页内容。

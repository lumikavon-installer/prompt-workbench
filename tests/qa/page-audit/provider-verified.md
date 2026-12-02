# 设置：模型服务实际 UI 补验

结论：25 项验收项，实际执行 24 项；passed 24、failed 0、blocked 1（窄屏及长文本布局未执行）。这是浏览器 fixture 下的 UI-only 结果，不代表原生配置持久化或真实模型连接验收通过。

## 入口、隔离与执行方式

- 项目：Prompt Workbench，入口 `http://127.0.0.1:1435/`，实际标题与页面已核实。
- 独占 CLI 会话：`page-cli-provider`。首命令按要求使用 `--init-script tests/qa/browser-fixture.js open http://127.0.0.1:1435`；下一命令为 `snapshot -i`，后续全部 CLI 命令显式携带同一 session。结束已执行 `close`，返回 `Browser closed`。
- 未加载 native 扩展，未使用其他浏览器会话，未停止 1435，未修改产品源码、依赖或共享 fixture，未运行全量测试。
- 页面操作使用 CLI click/fill/press；点击或按键后刷新 snapshot。DOM eval 用于读约束、disabled、焦点、提示及内存请求记录，也用于安装/控制下述合成 RPC。
- 只读参考：`ui/src/SettingsPanel.tsx`、`ui/src/ProviderConsent.tsx`、`ui/src/components.tsx`、`ui/src/api.ts`、`crates/provider/src/lib.rs`、`crates/provider/src/draft.rs`、首轮 `provider.md`。

## 合成 RPC 与限制

共享 fixture 的 provider.set 只做 Object.assign，缺少真实密钥状态语义；provider.test 固定成功。为避免将 fixture 缺失误记为产品问题，在本页面内包装 `__TAURI_INTERNALS__.invoke` 的 provider.set/provider.test：

- 仅更新 `window.__UI_FIXTURE__.provider` 内存；未写配置、数据库或磁盘业务文件。
- 根据已读源码模拟地址协议/回环 HTTP、非空模型、整数及范围、密钥清除互斥、不同目标需新密钥等校验；不是后端完整实现。
- provider.set 合成 hasApiKey 状态；provider.test 返回固定 `{ok:true, model, elapsedMs:12}`。
- 可将指定方法挂起，人工释放；可返回 `SYNTHETIC_PROVIDER_FAILURE: UI-only controlled failure`。
- 单独记录 `window.__PROVIDER_QA__.calls`，合成 key 在记录中脱敏。
- 使用的 `https://fixture.example/v1` 和 `http://127.0.0.1:9/ui-only/v1` 均仅作表单文本/合成 RPC 参数；没有向这些地址发网络请求。只输入明确的合成字符串密钥。

因此，下表的通过仅证明实际 UI 控件、浏览器约束、请求参数、提示及状态转换。真实凭据保留/删除、YAML 写入、Socket、TLS、认证、服务商计费、真实超时与重试、原生错误编码均未验收，也不计作本轮 passed。合成校验拒绝的场景只能证明 UI 正确显示该拒绝，不能证明原生后端行为。

## 逐项结果

沿用首轮 P01–P25 编号；每行按一个验收项计数，行内多个输入属于该项的检查步骤。

| ID | 控件/场景 | 状态 | 实际操作与观察 |
|---|---|---|---|
| P01 | 打开模型服务/读取初值 | passed | 点击设置与数据→模型服务；地址 fixture.example、模型 fixture-text、超时60000、重试1、密钥“已保存，留空保留”，key 输入为空。 |
| P02 | 合法 HTTPS/回环 HTTP 地址编辑 | passed | HTTPS 默认地址可保存；另填回环 HTTP 草稿后可打开测试确认，并以该地址传入合成 provider.test。未访问目标服务。 |
| P03 | 空地址/非法地址与协议 | passed | ftp://fixture.example/v1 和 invalid-address 均禁用测试；invalid-address 点击保存未增加 RPC。地址经 Ctrl+A/Backspace 清空后测试禁用，保存被 required 拦截，请求总数不变。 |
| P04 | 模型编辑与草稿保留 | passed | 编辑为 unsaved-test-model；取消确认后仍保留当前草稿。稍后关闭整个设置并重开，显示已保存模型 save-failure-draft，未保存草稿 discard-this-ui-draft 消失。 |
| P05 | 空白模型 | passed | 填一个空格，测试禁用；保存请求由页面合成 RPC 拒绝，UI 显示 INVALID_INPUT 非空模型错误。此处是错误呈现通过，并非前端拦截保存或原生验证通过。 |
| P06 | API Key 输入、遮罩、自动填充 | passed | 输入 synthetic-ui-only-key，snapshot 仅显示圆点；DOM 初值为空，autocomplete=off；已保存密钥未回填。 |
| P07 | 留空保留已有 key 的 UI 请求 | passed | 初始 key 留空，保存最大边界配置；provider.set 参数不含 apiKey，clearApiKey=false；合成状态仍显示已保存。真实凭据保留不在本轮范围。 |
| P08 | 清除已保存密钥 | passed | 勾选清除并保存，RPC 为 clearApiKey=true、无 apiKey；随后 UI 显示“尚未配置”，复选框复位。状态变化由页面合成响应提供。 |
| P09 | 新 key 与清除互斥 | passed | 先输入合成 key 再勾清除，输入立即清空；保持清除勾选时重新输入 key，清除立即取消。两个方向均实际操作。 |
| P10 | 超时1000/180000 | passed | 分别与重试0/2组合，实际点击保存成功；合成记录准确为1000和180000，UI显示模型配置已保存。 |
| P11 | 超时999/180001/小数/清空 | passed | 999、180001、1000.5 测试均禁用；点击保存均未增加请求。经 Ctrl+A/Backspace 清空后受控字段变0，测试禁用；保存约束提示 Value must be greater than or equal to 1000，请求不增加。 |
| P12 | 重试0/2 | passed | 分别与超时最小/最大值组合保存成功，记录值为0和2。 |
| P13 | 重试-1/3/小数/清空 | passed | -1、3、0.5 禁用测试，点击保存被浏览器约束拦截，请求总数不变；Ctrl+A/Backspace 清空后回显0，DOM validity.valid=true，测试可用。清空按0处理与当前受控值逻辑一致。 |
| P14 | 越界数值测试入口 | passed | 上述六个越界/小数值均观察到测试按钮 disabled，未打开确认、未调用 provider.test；首轮 A01 未复现。 |
| P15 | 保存成功与字段复位 | passed | 新合成 key 保存成功后 key 输入清空；清除保存后 clear 复位；重新读取内存 provider 的值显示于 UI，成功提示 role=status。 |
| P16 | 保存失败提示与重试 | passed | 挂起 provider.set 后释放为合成失败；role=alert 显示 SYNTHETIC_PROVIDER_FAILURE，模型草稿及 key 保留；关闭失败开关后实际重试保存成功。 |
| P17 | 保存期间忙状态 | passed | provider.set 挂起时 snapshot 中地址、模型、key、清除、超时、重试、保存及测试共8个控件全部禁用；DOM :disabled 逐一为true。释放失败后全部恢复。未用强制 DOM 点击绕过禁用。首轮 A03 未复现。 |
| P18 | 测试确认显示当前草稿 | passed | 已保存 HTTPS/模型 save-failure-draft，表单改为回环 HTTP/unsaved-test-model；确认弹窗实际显示新地址和新模型，完整 snapshot 核实。 |
| P19 | 同意门禁及重新打开重置 | passed | 未勾选时确认 disabled；勾选后确认可用；后续重新打开同意为false、确认再次禁用。 |
| P20 | 取消/关闭/Escape | passed | 三种关闭方式均实际执行；只关闭测试确认，设置仍在；记录没有新增测试/保存请求。取消前后计数5保持5，后续关闭/Escape时计数7保持7。 |
| P21 | 确认测试与单请求入口 | passed | 勾选后点击确认，弹窗关闭，记录新增一条 provider.test，包含 consent=true 及当前草稿；挂起时测试按钮禁用，确认按钮已卸载。未进行程序化并发强制调用，ref锁极限竞态不作本轮结论。 |
| P22 | 测试忙状态、失败与成功 | passed | 挂起测试时按钮显示“正在测试连接…”且禁用；释放失败出现 alert 并恢复测试按钮。重新同意并确认后显示“连接测试成功 · unsaved-test-model · 12 ms”。全部为合成响应。 |
| P23 | 测试草稿不保存 | passed | 两次测试期间内存保存值始终是原 HTTPS 地址和 save-failure-draft；新增记录只有 provider.test。关闭设置重开后仍是保存值，key草稿消失。仅证明 UI 未走 provider.set，不证明真实存储。 |
| P24 | 初始 Shift+Tab 与关闭焦点 | passed | 确认弹窗初始 Shift+Tab 将焦点环绕到“取消”，未逃出确认弹窗。中途一度观察到取消/Escape后焦点在BODY；末轮在重新打开设置后复验，取消及Escape均回到 DIV[role=dialog][aria-label=设置与数据]，未回BODY。最终焦点留在父对话框，详见下方记录。 |
| P25 | 小视口/长地址模型/截图 | blocked | 正常视口截图已完成并验证落盘；1258×566初始视口及1280×1000截图视口实际可见。未完成窄屏、长地址和长模型的输入/滚动验收，因此该综合项不计passed。 |

## 请求计数证据

实际记录模型相关写入/测试请求共8条：provider.set 6条，provider.test 2条。

| 次序 | 方法 | 场景 | 合成结果 |
|---|---|---|---|
| 1 | provider.set | 180000毫秒/重试2，空key保留 | 成功 |
| 2 | provider.set | 1000毫秒/重试0，新合成key | 成功 |
| 3 | provider.set | 清除key | 成功 |
| 4 | provider.set | save-failure-draft，挂起后失败 | SYNTHETIC_PROVIDER_FAILURE |
| 5 | provider.set | 同一草稿重试 | 成功 |
| 6 | provider.test | HTTP回环地址、unsaved-test-model，consent=true | 挂起后合成失败 |
| 7 | provider.test | 同一测试草稿重新确认 | 合成成功12ms |
| 8 | provider.set | 模型为空格 | 合成INVALID_INPUT，保存值不变 |

边界保存拦截的后段验证中请求计数始终为8。清空地址、关闭整个设置与重开、末轮取消与Escape均未增加该计数。表格的24项是UI验收项数量，不是CLI命令数或真实服务调用数。

## 缺陷及复查记录

- 当前末轮没有确认仍存在的产品缺陷。首轮静态 A01（测试边界）、A02（密钥互斥）、A03（保存等待编辑覆盖）对应 UI 修复均已实际观察。
- 中途焦点异常：从测试确认点击取消及按Escape，DOM曾报告 document.activeElement.tagName=BODY；当时父设置仍显示。随后只读源码可见 Modal 已有父对话框焦点回退。末轮重新打开设置再分别执行取消和Escape，均报告 `{tag:'DIV',role:'dialog',label:'设置与数据'}`，请求计数仍为8。按末轮运行结果，此现象不列为当前未修缺陷；本报告不推断中途代码热更新的具体时间，也不声称焦点恢复到原测试按钮。
- 命令操作失误不计产品缺陷：首次未引号的 @ref 被PowerShell当参数语法处理；一批带内层引号的文本选择器未命中；重新打开确认后曾误用过期ref。相关失败动作不计用例通过，之后依据新snapshot的带引号ref补做成功操作；未重启daemon或接管其他会话。空字符串fill的中间输出不作为清空证据，最终均通过Ctrl+A/Backspace补验。

## 截图与产物

- `tests/qa/page-audit/provider-verified.png`：1280×1000的模型服务页截图。
- 实际执行 `Get-Item tests/qa/page-audit/provider-verified.png | Select-Object FullName,Length`，返回文件长度 **117201字节**，绝对路径 `D:\Desktop\prompt-workbench\tests\qa\page-audit\provider-verified.png`。
- CLI没有wrapper artifactVerification；上述Get-Item是落盘验证，不能替代原生验收证据。
- `page-cli-provider`已关闭；仅新增本报告与要求截图，产品源码及共享fixture未修改。

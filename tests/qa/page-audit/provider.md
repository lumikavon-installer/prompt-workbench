# 设置：模型服务独立 UI 验收

状态：浏览器验收受阻；源码审查完成，等待主 Agent 提供已核实的本项目入口。

## 范围与隔离

- 仅使用显式独立浏览器会话 `qa-provider`。
- 首次按任务给定地址 1420，之后按主 Agent 更正地址 1421；两者均被主 Agent 确认为其他项目入口，所有相关页面结果已排除，不归因于本产品。
- 两次入口均仅显示错误页，没有进入本项目设置。未操作真实模型服务、凭据、开机启动或真实配置。
- 使用 `tests/qa/browser-fixture.js`，未改共享 fixture 或产品源码。fixture 的 provider.set 缺少原生校验/密钥状态逻辑，provider.test 固定合成成功，不得作为业务通过证据。
- 工具未暴露 hashline read/edit（检索仅返回 read）；源码只读使用 read。未编辑源码。
- agent_browser_code 返回 requires a published Pi conversation；原生 agent_browser 多次出现 daemon configuration conflict，后经 fresh 一度恢复。主 Agent 要求停止重试，已遵守。

## 用例计数与控件表

实际完成本产品浏览器用例：0；计划用例：25；受阻：25。源码审查不计作 UI passed。

| ID | 控件/场景 | 状态 | 预期与静态证据 |
|---|---|---|---|
| P01 | 打开模型服务/加载已保存值 | blocked | provider.get 读取 Config，不返回明文 key |
| P02 | 地址合法 HTTP/HTTPS 编辑 | blocked | type=url required；测试 validDraft 检查协议 |
| P03 | 地址空白/非法协议 | blocked | 保存 HTML 验证；测试按钮禁用 |
| P04 | 文本模型编辑/草稿保留 | blocked | 仅修改本地 config state |
| P05 | 空白文本模型 | blocked | 测试禁用；保存依赖后端拒绝 |
| P06 | API Key 输入/遮罩/自动填充 | blocked | apiKey 独立 state，autoComplete=off；需实际 DOM 核实类型 |
| P07 | 留空保留已有 key | blocked | 保存省略空字符串 apiKey；原生保留旧值 |
| P08 | 清除已有 key | blocked | clearApiKey=true；原生清除 document.key |
| P09 | 新 key 与清除互斥 | blocked | 静态发现 A02 |
| P10 | 超时最小1000/最大180000保存 | blocked | number min/max，原生同边界 |
| P11 | 超时999/180001/小数/清空保存 | blocked | number min/max/默认step；清空转为0 |
| P12 | 重试0/2保存 | blocked | number min=0 max=2 |
| P13 | 重试-1/3/小数/清空保存 | blocked | HTML边界；清空转为0（合法），需UX验证 |
| P14 | 越界数值点击测试 | blocked | 静态发现 A01 |
| P15 | 保存成功及 key/clear 状态复位 | blocked | 成功后清空apiKey/clearKey并重新provider.get |
| P16 | 保存失败提示/重试 | blocked | action catch→error role=alert，finally释放busy |
| P17 | 保存期间重复点击与继续编辑 | blocked | 按钮禁用，输入未禁用；静态发现 A03 |
| P18 | 测试弹窗地址/模型为当前草稿 | blocked | testDraft 捕获当前config并通过target传入 |
| P19 | 未勾选同意禁止确认 | blocked | disabled={!config || !accepted} |
| P20 | 取消/关闭/Escape不请求不保存 | blocked | onCancel仅setTestDraft(null)；Modal Escape支持 |
| P21 | 确认测试/重复确认锁 | blocked | consent:true，testLock useRef防重 |
| P22 | 测试忙状态/失败/成功提示 | blocked | 测试按钮显示正在测试，catch error/finally释放 |
| P23 | 草稿测试不落库 | blocked | 测试路径仅provider.test，不调用provider.set；原生draft.rs仅load/request |
| P24 | Tab/Shift+Tab/焦点恢复 | blocked | Modal有focus trap与prior.focus；需真实嵌套弹窗操作 |
| P25 | 小视口/滚动/长地址模型/截图 | blocked | 尚无本产品可见页面，不能下视觉结论 |

## 确定的静态问题（待浏览器复现，不称UI已复现）

### A01 · P2 · 测试连接绕过超时/重试边界校验

位置：ui/src/SettingsPanel.tsx 的 validDraft（约45–49行）、数字输入（约190–191行）及 type=button 测试连接（约195行）；crates/provider/src/lib.rs:481；crates/provider/src/draft.rs:48。

复现步骤：模型和HTTP地址合法，超时填999或180001，或者重试填3；点击测试连接，勾选同意并确认。

期望：在表单内立即指出超时应1000–180000、重试应0–2，不进入外发确认。

实际（源码可证明）：validDraft只校验URL及非空model；测试是type=button，不触发表单原生constraint validation；直接捕获越界值并provider.test。原生validate_settings拒绝INVALID_INPUT；共享fixture会错误地合成成功，因此必须扩展会话fixture模拟原生拒绝后再做UI复现。

建议：提取统一draft有效性（整数、范围、非空），测试入口调用form.reportValidity或同一校验；提供贴近字段的提示。共享fixture的合成成功不是产品通过。

### A02 · P2 · 密钥输入和清除同时启用，生成互斥请求

位置：ui/src/SettingsPanel.tsx 的 apiKey/clearKey 控件及provider.set/provider.test payload；crates/provider/src/lib.rs:250–255；crates/provider/src/draft.rs:57–64。

复现步骤：输入任意合成新密钥，同时勾选清除已保存密钥；保存，或同意后测试。

期望：明确两者互斥，选清除时清空/禁用新密钥或即时展示互斥说明。

实际（源码可证明）：两个控件无互斥，提交同时有apiKey及clearApiKey:true。原生明确拒绝 Cannot save and clear a key in the same request / Cannot supply and clear a key in the same request。

建议：互斥交互或统一草稿校验，避免用户完成确认后才看到技术错误。

### A03 · P2 · 保存等待期间的新草稿会被完成回调覆盖

位置：ui/src/SettingsPanel.tsx provider.set 的成功回调 setApiKey("") / setClearKey(false) / setConfig(await provider.get)，及未绑定busy的服务表单inputs。

复现步骤：会话fixture将provider.set延迟；点击保存A，等待期间输入模型B/新合成key或切换清除；释放保存请求。

期望：保存期间禁止编辑，或保留保存发起后的新草稿，显示已保存A。

实际（源码可证明）：只有保存/测试按钮使用busy，字段仍能编辑；回调不检查草稿版本，重新读取后覆盖模型B并清空之后输入的新key/clear。造成未保存编辑丢失。

建议：给服务表单加fieldset disabled={busy}，或按草稿版本保护回写。需要延迟fixture UI实操验证后确认缺陷截图。

## 已审查的正常设计（仅静态，不计passed）

- 测试捕获draft快照后才弹确认，弹窗显示当前地址/模型；取消不会调用provider.test。
- ProviderConsent的同意复选框初始false，确认依赖accepted。
- 测试ref锁防重复，finally恢复testing；测试和保存失败均有role=alert。
- 原生test_draft为只读配置测试；不同地址无新key有NEW_KEY_REQUIRED保护。
- 保存失败不会清空key和clear state。

## 证据限制

未取得本产品页面，不能提供有效本产品截图；不得将错误项目页面保存为provider.png并冒充验收证据。待主Agent提供核实入口后补实操及artifactVerification截图。未重跑全套测试，未新增依赖。

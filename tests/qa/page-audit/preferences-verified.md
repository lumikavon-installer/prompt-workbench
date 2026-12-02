# 桌面偏好实际 UI 补验

对象：Prompt Workbench，http://127.0.0.1:1435/。本轮使用 agent-browser CLI 独占会话 `page-cli-preferences`，首命令加载 `tests/qa/browser-fixture.js`。没有加载 native 扩展、使用默认或 qa-* 会话，也没有修改产品源码、共享 fixture、依赖或停止 1435 服务。已关闭自己的浏览器会话。

结论：实际执行 **25 项 UI 检查：24 passed、1 failed（P3 排版）**。另 **4 项原生能力 blocked**，未计入实际执行数；合计登记 29 项。未发现本范围内的功能性 UI 阻断。所有 passed 仅表示浏览器合成环境内的 UI 行为，不能作为原生验收通过。

源码参考：`ui/src/SettingsPanel.tsx`、`ui/src/Titlebar.tsx`、`ui/src/i18n.tsx`，均只读。指定参考报告 `tests/qa/page-audit/preferences.md` 在本轮读取与文件检索时不存在，因此没有据此推断结论。本轮没有运行全量或新增测试；主 Agent 提供的 23 项回归通过不计入本轮执行数。

## 逐项结果

| # | 检查 | 结果 | 实际操作与证据 |
| --- | --- | --- | --- |
| 1 | 打开桌面偏好 | passed | 从“设置与数据”打开，默认选中桌面偏好；语言、快捷键、恢复默认、两个复选框、保存均可见可操作。初值 zh-CN / Alt+Shift+P / false / false。 |
| 2 | 中文切英文 | passed | 选择 English，snapshot 确认设置、侧栏、主界面及标题栏按钮更新；eval 确认 html.lang=en、document.title=Prompt Workbench；RPC 为 desktop.set({locale:'en'})。 |
| 3 | 英文回切中文 | passed | 选择简体中文，snapshot 确认所有上述 UI 文案回切，RPC 仅发送 locale。最终清理时再次回切中文。 |
| 4 | 快捷键输入 | passed | fill Ctrl+Alt+K，snapshot 确认输入值；随后另测 Ctrl+Alt+J。 |
| 5 | 开机启动草稿 | passed | 点击由 false→true，snapshot checked=true；fixture 持久对象仍 false，说明保存前未提交。 |
| 6 | 静默启动草稿 | passed | 点击由 false→true，snapshot checked=true；保存前 fixture 持久对象仍 false。 |
| 7 | 切换标签保留草稿 | passed | 快捷键 Ctrl+Alt+K、两个 true 状态下，点击模型服务，再点击桌面偏好，三个草稿完整保留。 |
| 8 | 保存自定义桌面偏好 | passed | 点击保存，最后请求精确为 {globalShortcut:'Ctrl+Alt+K',autoStart:true,silentStart:true}，fixture 对象同步，role=status 显示“桌面偏好已保存”。 |
| 9 | 恢复默认快捷键只改草稿 | passed | 点击恢复默认，输入变 Alt+Shift+P；fixture 已存快捷键仍 Ctrl+Alt+K；两个开关仍 true。 |
| 10 | 左右方向键标签导航 | passed | 从桌面偏好 ArrowRight→模型服务，activeElement 与 selected 均模型服务；桌面偏好 ArrowLeft→本地服务，再 ArrowRight→桌面偏好，跨边界正常。每次 press 后刷新 snapshot。 |
| 11 | Home/End 标签导航 | passed | 模型服务 End→本地服务，Home→桌面偏好，选中 panel 正确。 |
| 12 | Tab 顺序与隐藏 panel | passed | 从已聚焦的桌面偏好标签逐次 Tab：panel→语言→快捷键→恢复默认→开机启动→静默启动→保存；未进入隐藏 panel。逐次 snapshot 与 activeElement 取证。 |
| 13 | 空格操作两个开关 | passed | Tab 聚焦开机启动后 Space：true→false；Tab 到静默启动后 Space：true→false，snapshot 均确认。 |
| 14 | Enter 保存 | passed | Tab 到保存按钮 Enter，fixture 已存 Alt+Shift+P / false / false，并显示成功提示。等待期间按钮禁用后 activeElement 会落到 body；保存本身完成，本项不代表验证了原位焦点恢复。 |
| 15 | 保存 busy 互斥 | passed | 仅在自己的页面 eval 包装 desktop.set 为待释放 Promise；点击保存后 snapshot 与 :disabled 检查确认语言、快捷键、恢复默认、两个开关、保存共六控件全部禁用。 |
| 16 | 保存失败与草稿保留 | passed | 拒绝该合成 Promise，Error('UI_ONLY_SHORTCUT_CONFLICT: synthetic conflict')；role=alert 可见，草稿 Ctrl+Alt+J 保留，已存仍 Alt+Shift+P，控件恢复可用。此处只是错误呈现测试，不证明真实快捷键冲突检测。 |
| 17 | 失败后重试 | passed | 再点击保存，snapshot 再次为 busy；释放到原 fixture RPC，成功状态出现、alert 清空、Ctrl+Alt+J 写入 fixture。随后恢复原 invoke。 |
| 18 | 切语言保留快捷键草稿 | passed | 窄屏英文下点击恢复默认后切中文，快捷键仍 Alt+Shift+P，再保存成功；locale 的立即保存没有吞掉未提交快捷键草稿。 |
| 19 | 窄屏控件可用性 | passed | viewport 390×844，设置 dialog x=12,width=366，内容及 panel 宽328；全部偏好控件在 dialog 内，无控件横向溢出；实际点击恢复默认、切语言、保存完成。 |
| 20 | 窄屏英文标签排版 | failed | 390×844 下 Desktop preferences 被排成 Desktop / preference / s，词尾 s 独占一行。其余控件可见可操作。见 P3 缺陷和主截图。 |
| 21 | 桌面宽度英文布局 | passed | 1280×900 英文截图已查看：四标签单行、表单和说明完整、保存及关闭可见；未见重叠或截断。 |
| 22 | 关闭再开读取保存值 | passed | 窄屏保存默认值后点击关闭再打开，snapshot 为 Alt+Shift+P / false / false，初始焦点位于 role=dialog。只证明本页 fixture 内存读取。 |
| 23 | 初始 Shift+Tab trap | passed | 重开后未点击任何内部控件，直接 Shift+Tab，activeElement 为保存按钮，仍在 dialog 内。 |
| 24 | 最后控件 Tab 环回 | passed | 保存按钮再 Tab，activeElement 为“关闭”，仍在 dialog 内。 |
| 25 | Escape 与焦点返回 | passed | 最后 press Escape，snapshot 无设置面板，dialogCount=0，焦点返回“设置与数据”。 |
| 26 | 原生全局快捷键注册与真实冲突 | blocked | 浏览器 fixture 不接系统快捷键；没有执行真实 OS 注册或触发。 |
| 27 | 系统开机启动注册 | blocked | fixture 不写系统启动项，不能证明实际开机启动。 |
| 28 | 原生静默启动、托盘及关闭到托盘 | blocked | 无原生窗口与托盘；只验证草稿及 RPC 参数，不声称系统效果通过。 |
| 29 | 设置磁盘持久化及重启保留 | blocked | fixture 仅内存，没有实际重启桌面应用或验证配置文件。 |

## 缺陷

**PREF-UI-01，P3：窄屏英文标签拆词。**

复现：打开设置→语言 English→viewport 390×844。桌面偏好标签宽 79px，文本显示为 `Desktop` / `preference` / `s`。预期窄屏时标签保持完整词或采用可读的滚动/布局方式，避免单个词尾独占一行。本项为排版问题，点击与键盘导航不受阻。证据：`preferences-verified.png`。

另外记录但未升级为本轮缺陷：390px 视口下 documentElement.scrollWidth=415（背景页面有25px横向溢出），设置 dialog、tablist、panel 的 scrollWidth 均等于 clientWidth；不能据此归因为桌面偏好控件溢出。Enter 保存后因 busy 禁用焦点按钮，观察到焦点暂落 body，本轮未进一步覆盖保存后的原位焦点恢复。

## Fixture 与执行限制

- 全程 UI-only。共享 fixture 用 __TAURI_INTERNALS__ 合成 RPC 和事件，没有访问真实 Socket、模型服务或系统设置；未使用真实凭据、外网或其他项目。
- desktop.set 只合并内存对象，`effectiveShortcut` 固定为 `shift+alt+KeyP`，`autoStartEnabled` 固定 false。保存自定义快捷键/启动草稿后运行状态提示仍显示固定旧值属于 fixture 限制，不列产品 bug。
- busy/error 检查通过本会话页面 eval 临时包装 invoke，手动释放 Promise 或注入明确带 UI_ONLY 前缀的合成错误；没有修改共享 fixture。成功重试后已恢复原 invoke。
- 没有点击标题栏原生窗口控制；语言切换时只核实其英文/中文可访问名称。
- 首次 click 在 PowerShell 中未给 @e4 加引号，被 shell 解析导致 CLI 参数缺失；执行一次 snapshot 恢复检查，之后使用带引号 refs 正常执行，没有 daemon 重启或恢复循环。该失败不计产品检查用例，也不是产品 bug。
- click/press/select 后均刷新 snapshot；依赖变更后的操作使用最新 snapshot 中 refs。没有接管其他页面。

## 截图与落盘验证

| 文件 | 视口/内容 | Get-Item Length |
| --- | --- | ---: |
| [preferences-verified.png](./preferences-verified.png) | 390×844，英文桌面偏好，含窄屏标签拆词 | 46550 bytes |
| [preferences-verified-desktop.png](./preferences-verified-desktop.png) | 1280×900，英文桌面偏好 | 113079 bytes |

两张截图都通过 read 实际查看，并通过 PowerShell Get-Item 验证文件非空；CLI 无 wrapper artifactVerification，因此不声称取得该字段验证。结束前本会话 fixture 已恢复 zh-CN / Alt+Shift+P / false / false，Escape 关闭设置后执行 `agent-browser --session page-cli-preferences close`，返回 Browser closed。

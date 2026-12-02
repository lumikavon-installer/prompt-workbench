# 独立最终 UI 回归

结论：8 条原失败观察全部实际复验 **pass（8 pass / 0 fail / 0 blocked）**，对应 7 个独立缺陷。结论限定为真实 Chromium 界面配合合成 RPC 的 UI 行为，不外推为 native、数据库持久化、真实文件选择器或 Socket 验收。主 Agent 提供的 28 个 jsdom 回归结果未计入本报告。

执行时间：2026-10-22，约 10:10–10:15（环境本地时间）。入口 `http://127.0.0.1:1435/`，标题 `Prompt Workbench · 提示词工作台`。只使用 PowerShell agent-browser CLI、独占 session `page-cli-final`。首次命令为：

```powershell
agent-browser --session page-cli-final --init-script tests/qa/browser-fixture.js open http://127.0.0.1:1435
```

后续每条浏览器命令均显式带相同 session；未加载 native 扩展，未访问其他会话。操作包括实际 click、mouse down/up right、press、focus、fill、select；eval 仅用于内存 RPC 注入、状态/焦点读取和滚动证据区域，没有通过 eval 实现被测的保存、重试、启停或关闭动作。

## 原失败观察逐项结果

| 原报告 / 原编号 | 状态 | 实际操作、断言和结果 | 截图 |
| --- | --- | --- | --- |
| categories-verified.md C35 | **pass** | 产品分类 Shift+F10 → 重命名 → 点击取消，activeElement 为 BUTTON / 产品，随后 Shift+F10 三个菜单项正常出现。另走菜单重命名 → Escape，同样回产品按钮并可再次 Shift+F10。随后实际 hover 产品、mouse down right / mouse up right 打开右键菜单，再走 Rename → Cancel；又走 Shift+F10 → ArrowDown → Enter → Escape，均回原按钮，最后 Shift+F10 正常。 | [取消后菜单](final-categories.png)、[Escape 后菜单](final-categories-escape.png)、[鼠标右键路径与再开菜单](final-categories-right-click.png) |
| editor-verified.md #17 / E-01 | **pass** | 打开产品评审提示词，focus Monaco textarea → Ctrl+F（实际 snapshot 有 Find 和 Close Escape）→ Escape → 描述输入框填“最终UI CtrlS验证” → Ctrl+S。内存 savedDescription 精确为新值、revision 1→2；隐藏 find-widget 仍存在 aria-hidden=true，保存按钮 disabled。接着 Ctrl+P 后 activeElement 的 aria-label=搜索提示词；Ctrl+N 后列表从2变3，新增未命名提示词并打开新编辑器，RPC 确认 prompts.create。 | [CtrlS 后已保存](final-editor-save.png) |
| history-verified.md #30 / HV-1 | **pass** | 私有 fixture 两侧各51条，先成功加载获得总数和分页。令 debug.list 拒绝，实际点击版本下一页：版本1条末页保留、版本总数51及分页保留；调试标题为“调试记录 · —”，无“暂无”、无调试分页。反向令 versions.list 拒绝并点重试：50条调试行保留、调试总数51及分页保留；版本标题为“版本历史 · —”，无“暂无”、无版本分页。结束前英文状态再次验证两方向，各成功侧50行，错误文字明确对应失败接口。清除错误后点击 Retry，两侧恢复。 | [调试列表失败](final-history-run-failure.png)、[版本列表失败](final-history-version-failure.png) |
| history-verified.md #31 / HV-2 | **pass** | versions.get 注入错误，点击版本1行，出现重试；清除错误并清空本会话调用日志，实际点击错误旁重试。新增日志**仅一条** versions.get，参数 `{id:'fixture-one',version_id:'final-v1'}`，与失败详情相同；`.diff` 存在，显示历史版本1和当前版本2，没有用 list 代替 get。 | [同详情重试成功](final-history-detail-retry.png) |
| backup-verified.md #19 / BAK-V1 | **pass** | 复用只读 backup-verified-fixture.js，在独占页 eval 安装。三轮分别合成返回 final-cancel.json、final-x.json、final-escape.json。每轮实际点导入打开内层，再分别点击取消、点击内层X、按 Escape；均只剩1个父设置 dialog，activeElement 为 DIV，closest dialog aria-label=设置与数据，未落 BODY。返回父 dialog 是本次验收标准；未宣称精确返回导入按钮。三轮日志只有3次 plugin:dialog\|open，没有 backup.import_file。 | [取消](final-backup-cancel.png)、[X](final-backup-x.png)、[Escape](final-backup-escape.png) |
| backup-verified.md #20 / BAK-V1 | **pass** | 上述三轮每次关闭内层后，不点击或重新 focus 任何控件，直接再按一次 Escape；三次 dialogCount 均为0，取消按钮路径还确认焦点回设置与数据按钮。与上一条共用一个独立缺陷。 | 同上三张（截图状态为第二次 Escape 前，第二次关闭由 DOM 计数证明） |
| system-verified.md #20 / SYS-VER-01 | **pass** | 本地服务 tab → focus tab → Tab 到 panel → Tab 到停止按钮，读取焦点文字“停止本地服务”；Enter，合成 socket.stop 经160ms延迟后完成，running=false，activeElement BUTTON / 启动本地服务。**不重新 focus**，直接再 Enter；socket.start 完成，running=true，activeElement BUTTON / 停止本地服务。调用顺序 stop→info/status→start→info/status。截图有按钮焦点环。瞬时 snapshot 曾捕获 disabled busy，结论取随后完成态 DOM。 | [停止完成](final-system-stop.png)、[启动完成](final-system-start.png) |
| preferences-verified.md #20 / PREF-UI-01 | **pass** | 设置桌面偏好实际选择 English，viewport设390×844。截图人工检查 Desktop preferences 完整单行，没有 preference/s 拆分；四标签两列：x=31/197，y=113.203/152.203，宽162、高35。dialog clientWidth=scrollWidth=364，无 dialog 横向溢出。Desktop preferences、Model service、Backup & migration、Local service 均可读。 | [390px 英文两列](final-preferences-390-en.png) |

## 合成数据与证据边界

新增私有文件 [final-private-fixture.js](final-private-fixture.js)，仅作为本独占页面 eval 输入：包装 versions.list/get、debug.list/get、socket.start/stop/status、system.info；其余委托共享 fixture。版本与调试各51条，`fail` 指定某个现有接口返回明确的 `FINAL_UI_ONLY_*_FAILED`；详情返回 snapshot Prompt；启停有160ms合成延迟，状态在内存变化。脚本不操作被测 DOM 焦点。没有将共享 fixture 缺少方法算作产品缺陷。

备份使用已有 [backup-verified-fixture.js](backup-verified-fixture.js)，未修改它，所有路径均为 C:/ui-only 下合成字符串，未打开真实文件或执行真实导入。没有外网模型请求、真实凭据、业务磁盘写入、真实 Socket 启停，也没有运行全量测试。产品源码、共享 browser-fixture.js 和依赖均未修改。

一次分类复验中沿用旧 e28 ref，CLI 返回 Unknown ref；该命令未打开重命名，随后的菜单 Escape不计为重命名 Escape 通过。后来使用当前菜单与 ArrowDown/Enter 真正打开重命名并复验 Escape，且另外补走鼠标右键路径。因此该定位错误不影响上述结论，也不算产品错误。

## 截图落盘校验

执行 `Get-Item tests/qa/page-audit/final-*.png | Select-Object Name,Length`，全部非空。下列为最终 Length；最终的 History 两张在英文复验时更新过。已使用 read 实际查看390px英文、本地服务焦点、备份父层、History错误现场；截图不能单独证明瞬时焦点/RPC/第二次关闭，表格中的 DOM 与调用日志为对应补充证据。

| 文件（均在 tests/qa/page-audit/） | Length bytes |
| --- | ---: |
| final-backup-cancel.png | 100797 |
| final-backup-escape.png | 101768 |
| final-backup-x.png | 101577 |
| final-categories-escape.png | 63532 |
| final-categories-right-click.png | 85601 |
| final-categories.png | 49878 |
| final-editor-save.png | 61837 |
| final-history-detail-retry.png | 61992 |
| final-history-run-failure.png | 89094 |
| final-history-version-failure.png | 86229 |
| final-preferences-390-en.png | 48121 |
| final-system-start.png | 97259 |
| final-system-stop.png | 97317 |

收尾已执行 `agent-browser --session page-cli-final close`，返回 `✓ Browser closed`。随后 `Get-NetTCPConnection -LocalPort 1435 -State Listen` 计数为1，1435服务保留。

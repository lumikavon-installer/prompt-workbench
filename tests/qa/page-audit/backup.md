# 设置：备份与迁移独立验收

结论：BLOCKED。实际完成本项目浏览器UI用例 0，已确认产品缺陷 0，源码候选问题 1。下表共18个预定用例，全部阻塞，不能作为通过证据。

## 环境与证据

- 独立会话：qa-backup；没有使用默认或其他浏览器会话。
- 初始按任务地址1420打开，snapshot显示“无法连接桌面服务”，fixture调用数组为空。主Agent随后确认1420、1421均属于其他项目，等待经源码核实的16371入口。没有继续测试其他项目功能，不将错误页面计入产品验收。
- qa-backup重新导航、get url、close均遇到同一daemon配置冲突。已停止重试。
- agent_browser_code指定session后报requires a published Pi conversation; relaunch without --no-session。
- 截图曾显式请求 D:/Desktop/prompt-workbench/tests/qa/page-audit/backup.png，但工具拒绝未验证页面；没有成功artifacts或artifactVerification，不能声称截图已生成。
- 已尝试关闭qa-backup，工具失败，关闭状态未能验证。
- 只读审查SettingsPanel.tsx、components.tsx、api.ts及共享fixture。没有修改产品、共享fixture、依赖或系统设置；没有真实模型调用或读取用户密钥。
- 当前没有暴露hashline read/edit工具；源码只读使用现有read与rg，无产品文件编辑。

## 逐控件用例

| # | 控件/场景 | 状态 | 静态证据及待验证项 |
|---|---|---|---|
| 1 | 进入备份与迁移 | blocked | 独立tabpanel，hidden/inert；尚无正确入口UI证据 |
| 2 | 导出打开保存选择 | blocked | SettingsPanel.tsx:185附近，JSON过滤、日期默认文件名 |
| 3 | 取消导出保存选择 | blocked | if(!path)return，不调用export RPC |
| 4 | 导出成功反馈 | blocked | backup.export_file(path)后设置成功消息，需观察status |
| 5 | 导出失败反馈 | blocked | action catch设置error，finally恢复busy；需注入失败 |
| 6 | 导出等待双按钮禁用 | blocked | 两按钮均disabled=busy或非桌面；需延迟模拟 |
| 7 | 导入打开文件选择 | blocked | multiple:false，directory:false，JSON过滤 |
| 8 | 取消导入文件选择 | blocked | 非string不设置backup，不弹确认 |
| 9 | 导入选择路径显示确认 | blocked | 192行提取跨平台basename，214行显示文件名与合并说明 |
| 10 | 二次确认取消按钮 | blocked | 215行setBackup(null)，不调用import RPC |
| 11 | 二次确认关闭X | blocked | Confirm由Modal onClose=onCancel实现 |
| 12 | 二次确认Escape | blocked | components.tsx:27使用closest(dialog)隔离父子监听 |
| 13 | 二次确认确认按钮 | blocked | 217行先关闭确认，再backup.import_file(path)，onImported刷新 |
| 14 | 导入成功计数反馈 | blocked | imported存在时追加数量，消息有role=status |
| 15 | 导入失败及恢复 | blocked | action catch/finally处理；需实际失败模拟 |
| 16 | 导入等待双按钮禁用 | blocked | 需延迟RPC验证 |
| 17 | 内层Tab/Shift+Tab及还原焦点 | blocked | 发现下述候选，未浏览器复现 |
| 18 | 父设置Escape、滚动及小视口 | blocked | 尚无正确项目截图和实际键盘证据 |

## 待验证候选 BAK-C1：容器初始焦点的Shift+Tab未拦截

状态：源码候选，未复现，不计已确认产品缺陷。建议严重度P2。

位置：ui/src/components.tsx Modal useEffect初始node?.focus()；41行只在activeElement===first时处理Shift+Tab，44行只在activeElement===last时处理正向Tab。dialog容器本身tabIndex=-1。

待复现步骤：设置→备份与迁移→选择合成JSON路径→内层确认出现后不先点击按钮，立即Shift+Tab→读取activeElement所属dialog→按Escape。

期望：焦点留在内层确认，Shift+Tab回到其最后按钮；Escape只取消确认。

源码风险：初始焦点在node而非first，Shift+Tab不会preventDefault，浏览器可能移至DOM上一个父设置控件；随后Escape可能关闭整个设置。实际行为必须在正确Chrome页面验证。

建议：循环处理activeElement===node的Shift+Tab及无可聚焦元素情形，或初始聚焦内层合适控件；验证双向循环和关闭后返回导入按钮。

现有正确保护：keydown的closest(dialog)隔离已存在，不能把旧版嵌套Escape双层同时关闭当作当前缺陷。

## Fixture限制

共享browser-fixture.js仅模拟Tauri RPC和合成数据，plugin:dialog默认undefined，backup.*默认空对象。未扩展时不能验证路径选择、计数、失败和busy等待；也不能替代原生文件对话框、磁盘备份、数据合并和Tauri权限验收。本轮未运行扩展fixture，无原生业务通过结论。

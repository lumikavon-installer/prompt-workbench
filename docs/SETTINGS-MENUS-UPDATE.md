# 设置标签页、右键菜单与连接测试

## 本次交付

### 设置与数据

沿用原有风格，拆分为四个顶部标签页：

- **桌面偏好**：语言、快捷键、开机与静默启动、运行状态。
- **模型服务**：AI 地址、文本/图像模型、密钥、超时和重试，以及保存与测试连接。
- **备份与迁移**：JSON 导入/导出。
- **本地服务**：Socket 和存储状态。

切换标签页不保存、不丢弃表单草稿，包括尚未保存的密码输入。隐藏面板使用 hidden/inert，不进入键盘焦点循环。标签页支持左右箭头及 Home/End；修复了外层弹窗对隐藏面板和嵌套确认弹窗的焦点处理。

### 右键菜单

禁用默认浏览器右键菜单，保留 Ctrl+C/Ctrl+V 等键盘编辑操作。

- 分类：筛选此分类、重命名、删除。
- 提示词：打开、收藏/取消收藏、创建副本、归档/取消归档、删除。

右击本身不改变当前编辑对象。动作针对被点击项及其版本号；删除需要确认，分类删除仍保留提示词并移为未分类。修改无关项不重置当前草稿；异步操作返回时也不覆盖请求期间新输入的内容。分类重命名失败会在重命名弹窗内展示错误，并保留输入。

菜单使用独立浮层并限制在视口内，支持 Shift+F10、菜单键、方向键、Home/End、Enter、Escape。点击外部、失焦和外部滚动可关闭；右键切换目标不会吞掉下一个菜单动作。

### 测试连接

“测试连接”测试**当前表单快照**，不先保存，不修改 YAML、SQLite 或调试记录。确认框展示该快照的地址和模型，不展示密钥，勾选确认后才发起短文本测试。

- 显式输入新密钥时只使用该密钥。
- 留空时，只有地址与已保存地址严格规范化匹配才可复用已保存密钥；更换目标地址必须提供新密钥。
- 清除密钥选项不会在测试时删除旧密钥，也不会偷偷复用旧密钥。
- 测试失败显示错误，成功显示模型与耗时；防止重复提交。
- 测试使用少量文本 Token，真实服务商仍可能收费，不会测试图像生成。

## RPC

新增 `provider.test`：

```json
{
  "baseUrl": "https://example.com/v1",
  "model": "model-id",
  "apiKey": "optional-new-key",
  "clearApiKey": false,
  "timeoutMs": 60000,
  "maxRetries": 1,
  "consent": true
}
```

结果为 `{ "ok": true, "model": "model-id", "elapsedMs": 123 }`。缺少明确同意先返回 `CONSENT_REQUIRED`；字段、URL、超时、重试及密钥格式校验沿用已有约束。不返回密钥或模型响应正文。

## 验证记录

| 检查 | 实际结果 |
| --- | --- |
| `npm --prefix ui test` | 6 个文件，79 项通过 |
| `npm run build` | TypeScript/Vite、Windows Release、MSI、NSIS 全部通过 |
| `cargo fmt --all -- --check` | 通过 |
| `cargo clippy --locked --workspace --all-targets -- -D warnings` | 通过 |
| `cargo test --locked --workspace` | 77 项通过，2 项真实 Socket 测试默认 ignored |
| `cargo test --locked -p prompt-transport --test socket_runtime -- --ignored` | 2 项真实 Windows Socket 测试通过 |
| 独立 QA `cargo test --locked --manifest-path tests/qa/Cargo.toml --target-dir target` | 33 项 + 1 项容量测试通过 |

Provider 测试使用本机临时 HTTP 监听器和假密钥，核验草稿 URL/model/auth、同地址密钥回退、拒绝跨地址复用、错误脱敏，并检查 YAML 字节、SQLite 配置和数据库/WAL 未改变。独立 QA 另外检查 `App` 路由的同意门禁及只读行为。

浏览器联调使用**隔离 Edge 会话与 UI-only mock fixture**，不是对 Tauri IPC 的原生验收：

- 实际渲染四组 Tab，切换后 URL、模型和密码草稿保持，隐藏面板只有一个可见。
- 用鼠标右键及 Shift+F10 打开菜单，打开菜单不选择提示词；收藏动作使用正确 id/revision，且不改动无关项。
- 确认框展示当前草稿目标；确认前无测试调用，确认后只调用 `provider.test`，没有配置保存调用。
- 760×540 英文视口下标签页不横向溢出。
- 新版焦点循环在可见控件间正确回绕，不落入隐藏标签页。
- 没有页面脚本错误。开发服务器的 Vite/React 调试提示不计为产品错误。

Fixture 位于 `tests/qa/browser-fixture.js`，不被生产代码导入；生产构建中也没有 `__UI_FIXTURE__` 标记。未访问真实模型、未写真实 AI 配置、未更改用户提示词。浏览器和临时开发服务器在结束后关闭。

证据文件（均已验证存在）：

- `tests/qa/evidence/settings-tabs.png`
- `tests/qa/evidence/settings-tabs-narrow-en.png`
- `tests/qa/evidence/category-menu.png`
- `tests/qa/evidence/prompt-menu.png`
- `tests/qa/evidence/draft-test-consent.png`

## 使用新版

程序及安装包已更新：`target/release/prompt-workbench.exe`、`target/release/bundle/msi/`、`target/release/bundle/nsis/`。

为保留现有未保存编辑，没有强制关闭运行中的旧实例。请从托盘**退出**，再打开新版；仅点关闭窗口会隐藏到托盘，不会加载新版本。

真实服务商的付费连通性、升级后原生鼠标菜单、安装包安装，以及 macOS/Linux 桌面行为未在本次重新验收。上述自动化通过不等于所有平台的产品发布验收完成。

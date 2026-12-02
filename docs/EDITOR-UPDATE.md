# 正文编辑与优化更新

## 本次行为

- 设置的模型服务移除图像模型字段，保留文本模型、服务地址、密钥、超时及重试设置。
- 桌面开发版标题栏提供“切换开发者工具”。Windows 使用当前 WebView2 浏览器进程识别 DevTools 窗口并正常关闭；发布版不编译控制入口，也不显示按钮。
- 正文使用本地打包的 Monaco Editor，支持 Markdown 高亮、行号、换行、查找替换与 Ctrl/Cmd+S。历史正文和优化预览使用只读 Monaco。
- 工作区只保留“编辑提示词”和“版本与记录”。移除原“变量与调试”“优化建议”标签页，以及原调试、优化应用/撤销和历史重新执行入口；已有历史记录仍可查看。
- 标题与描述使用纵向布局、独立最小高度与明确行高，两个控件之间保留 10px 间距。
- 正文栏新增“优化提示词”：捕获当前正文，包括未保存的内容；展示配置中的文本模型和接收地址，经确认后生成建议；预览原文和结果后可采纳到正文。采纳不自动保存，并可通过编辑器撤销。
- 模型生成期间若正文已改变，禁止将旧快照结果覆盖到新草稿。保存或元数据更新期间新增的编辑也会保留，并同步服务端 revision。

## 优化接口

`provider.optimize_draft` 接受：

```json
{"prompt":"当前正文草稿","consent":true,"constraints":["可选的原文保留片段"]}
```

返回 `{prompt, original, model}`。接口复用配置中的文本模型和 HTTP 请求链路，不创建或更新提示词、版本、优化记录，也不修改配置。现有 CLI 的 `provider.optimize` 仍保留原有版本冲突检查和记录语义。

优化指令借鉴参考项目“文本用户提示词优化”的方法，并在本项目中独立编写：明确目标、输入、输出和约束；保留意图、语言与硬性要求；不执行待优化提示词，不编造缺失事实；原样保留每个变量及其出现次数；只输出优化后的正文。输入以 JSON 数据隔离，输出继续进行非空、变量及显式原文约束校验。

参考来源：

- [基础用户提示词优化模板](https://github.com/linshenkx/prompt-optimizer/blob/develop/packages/core/src/services/template/default-templates/user-optimize/user-prompt-basic.ts)
- [专业用户提示词优化模板](https://github.com/linshenkx/prompt-optimizer/blob/develop/packages/core/src/services/template/default-templates/user-optimize/user-prompt-professional.ts)
- [用户提示词示例](https://github.com/linshenkx/prompt-optimizer/blob/develop/mkdocs/docs/zh/examples/user-prompt-examples.md)

## 验证记录

- `npm --prefix ui test`：9 个测试文件、91 项测试通过。
- `cargo test --locked -p prompt-provider`（Rust 1.99.1）：36 项测试通过，其中新增草稿优化测试使用真实 loopback HTTP mock，校验请求、模型、变量、输出失败及无持久化副作用。
- `npm --prefix ui run build`：TypeScript 与 Vite 构建通过，编辑器、Markdown 支持和 worker 均为本地资源，编辑器按需加载。
- `cargo check --locked -p prompt-workbench`（开发配置）：通过。
- Windows 桌面实测：标题和描述间距 10px，边界无重叠；中文、Markdown 与变量正文经 Monaco 编辑及 Ctrl+S 保存后读取一致（按平台换行归一）；DevTools 窗口已实际验证打开和关闭。
- 响应式边界：760×540 与 1440×912 下标题、描述均无重叠；760px 下没有页面横向溢出。
- 重启后的真实桌面 IPC：`provider.optimize_draft` 已可访问，未确认请求返回 `CONSENT_REQUIRED`；设置实测保留文本模型且无图像模型字段。
- 页面截图：`target/review-editor.png`。UI 验收数据使用 `target/devcheck-data`，没有写入真实提示词库。
- `npm run build`：发布版构建成功（退出码 0），生成 Windows MSI 与 NSIS 安装包。

本次没有向真实付费模型发送验收数据。LLM 链路由本地 HTTP mock 覆盖；实际优化文本取决于设置中的模型。

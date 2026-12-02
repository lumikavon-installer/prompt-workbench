import { useState } from "react";
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { App } from "./App";
import { HistoryPanel } from "./HistoryPanel";
import { SettingsPanel } from "./SettingsPanel";
import { SystemPanel } from "./SystemPanel";
import { Modal } from "./components";
import { I18nProvider } from "./i18n";
import type { Prompt } from "./types";

const { rpc } = vi.hoisted(() => ({ rpc: vi.fn() }));
vi.mock("./api", () => ({
  rpc,
  isDesktop: () => true,
  errorText: (error: unknown) => error instanceof Error ? error.message : String(error),
}));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async () => () => {}) }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn(), save: vi.fn() }));
vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => ({
    minimize: vi.fn(async () => {}), toggleMaximize: vi.fn(async () => {}),
    close: vi.fn(async () => {}), startDragging: vi.fn(async () => {}),
    isMaximized: vi.fn(async () => false), onResized: vi.fn(async () => () => {}),
  }),
}));

const prompt: Prompt = {
  id: "audit-prompt", title: "页面回归提示词", body: "当前正文", description: "回归检查",
  category: "产品", scene: "text", tags: [], favorite: false, archived: false,
  created_at: "2026-10-17T00:00:00Z", updated_at: "2026-10-17T00:00:00Z", revision: 2,
};
const prefs = { locale: "zh-CN", globalShortcut: "Alt+Shift+P", autoStart: false, silentStart: false, trayAvailable: true };
const config = { baseUrl: "https://audit.example/v1", model: "audit-model", timeoutMs: 60000, maxRetries: 1, configured: true, hasApiKey: true };
const info = { version: "0.1.0", dataDirectory: "audit-data", socket: "audit.sock" };
const version = (revision: number) => ({ id: `v${revision}`, revision, created_at: prompt.created_at });
const run = (id: string) => ({ id, mode: "provider", created_at: prompt.created_at });

function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (reason: unknown) => void;
  const promise = new Promise<T>((yes, no) => { resolve = yes; reject = no; });
  return { promise, resolve, reject };
}
function calls(method: string) { return rpc.mock.calls.filter(([name]) => name === method); }
function historyView(revision = prompt.revision) {
  return <I18nProvider><HistoryPanel prompt={{ ...prompt, revision }} dirty={false} onRestore={vi.fn()} onError={vi.fn()} /></I18nProvider>;
}
async function modelSettings() {
  render(<I18nProvider><SettingsPanel onImported={vi.fn()} /></I18nProvider>);
  await screen.findByDisplayValue(config.baseUrl);
  fireEvent.click(screen.getByRole("tab", { name: "模型服务" }));
}

beforeEach(() => {
  rpc.mockReset();
  rpc.mockImplementation(async (method: string, params?: Record<string, unknown>) => {
    switch (method) {
      case "settings.get": case "desktop.get": return { ...prefs };
      case "desktop.set": return { ...prefs, ...params };
      case "provider.get": return { ...config };
      case "provider.set": return {};
      case "system.info": return { ...info };
      case "socket.status": return { running: true, path: info.socket };
      case "prompts.list": return { items: [{ ...prompt }], total: 1 };
      case "categories.list": return { items: ["产品"] };
      case "prompts.touch": return prompt;
      case "versions.list": return { items: [version(2)], total: 1 };
      case "debug.list": return { items: [], total: 0 };
      default: throw new Error(`Unexpected RPC: ${method}`);
    }
  });
});

describe("HistoryPanel 页面回归", () => {
  it("同一提示词 revision 更新后重新读取并展示新版本和调试记录", async () => {
    const base = rpc.getMockImplementation()!;
    rpc.mockImplementation((method, params) => {
      if (method === "versions.list") return Promise.resolve({ items: [version(calls(method).length === 1 ? 2 : 3)], total: 1 });
      if (method === "debug.list") return Promise.resolve({ items: calls(method).length === 1 ? [] : [run("new-run")], total: calls(method).length === 1 ? 0 : 1 });
      return base(method, params);
    });
    const { rerender } = render(historyView());
    await screen.findByRole("button", { name: /版本 2/ });
    expect(screen.getByText("暂无调试记录")).toBeInTheDocument();
    rerender(historyView(3));
    expect(await screen.findByRole("button", { name: /版本 3/ })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /版本 2/ })).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: /模型调试/ })).toBeInTheDocument();
    expect(calls("versions.list")).toHaveLength(2);
    expect(calls("debug.list")).toHaveLength(2);
  });

  it.each(["version", "run"] as const)("%s 详情未完成时翻页，解除忙碌且忽略迟到的详情", async (kind) => {
    const pending = deferred<object>();
    const base = rpc.getMockImplementation()!;
    rpc.mockImplementation((method, params) => {
      if (method === "versions.list") return Promise.resolve({ items: [version(params.offset ? 1 : 2)], total: 51 });
      if (method === "debug.list") return Promise.resolve({ items: [run(params.offset ? "new-run" : "old-run")], total: 51 });
      if (method === "versions.get" || method === "debug.get") return pending.promise;
      return base(method, params);
    });
    render(historyView());
    await screen.findByRole("button", { name: /版本 2/ });
    fireEvent.click(screen.getByRole("button", { name: kind === "version" ? /版本 2/ : /模型调试/ }));
    expect(screen.getByRole("status")).toHaveTextContent("正在读取记录详情…");
    fireEvent.click(screen.getByRole("button", { name: kind === "version" ? "版本下一页" : "调试下一页" }));
    await waitFor(() => expect(screen.queryByRole("status")).not.toBeInTheDocument());
    expect(screen.getByText("51–51 / 51")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: kind === "version" ? "版本上一页" : "调试上一页" })).toBeEnabled();
    await act(async () => pending.resolve(kind === "version"
      ? { id: "v2", revision: 2, snapshot: { body: "迟到版本正文" } }
      : { id: "old-run", mode: "provider", rendered: "迟到记录正文", result: { text: "迟到输出" } }));
    expect(screen.queryByLabelText("历史版本 2")).not.toBeInTheDocument();
    expect(screen.queryByLabelText("记录正文")).not.toBeInTheDocument();
    expect(screen.queryByText("迟到输出")).not.toBeInTheDocument();
    expect(screen.queryByRole("status")).not.toBeInTheDocument();
  });

  it("debug.list 失败仍展示成功的版本，重试后恢复调试记录", async () => {
    const base = rpc.getMockImplementation()!;
    rpc.mockImplementation((method, params) => method === "debug.list"
      ? calls(method).length === 1 ? Promise.reject(new Error("调试列表暂时不可用")) : Promise.resolve({ items: [run("recovered")], total: 1 })
      : base(method, params));
    render(historyView());
    expect(await screen.findByRole("alert")).toHaveTextContent("调试列表暂时不可用");
    expect(screen.getByRole("button", { name: /版本 2/ })).toBeInTheDocument();
    expect(screen.queryByText("暂无调试记录")).not.toBeInTheDocument();
    expect(screen.getByText("调试记录 · —")).toBeInTheDocument();
    fireEvent.click(within(screen.getByRole("alert")).getByRole("button", { name: "重试" }));
    expect(await screen.findByRole("button", { name: /模型调试/ })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /版本 2/ })).toBeInTheDocument();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });
  it("详情失败时重试重新读取同一详情而不重载列表", async () => {
    const base = rpc.getMockImplementation()!;
    rpc.mockImplementation((method, params) => method === "versions.get"
      ? calls(method).length === 1 ? Promise.reject(new Error("详情暂时不可用")) : Promise.resolve({ id: "v2", revision: 2, snapshot: { body: "重试恢复的正文" } })
      : base(method, params));
    render(historyView());
    fireEvent.click(await screen.findByRole("button", { name: /版本 2/ }));
    expect(await screen.findByRole("alert")).toHaveTextContent("详情暂时不可用");
    fireEvent.click(screen.getByRole("button", { name: "重试" }));
    expect(await screen.findByLabelText("历史版本 2")).toHaveValue("重试恢复的正文");
    expect(calls("versions.get")).toHaveLength(2);
    expect(calls("versions.list")).toHaveLength(1);
  });
});

describe("SystemPanel 页面回归", () => {
  it("刷新期间禁用刷新和服务动作，重复点击不会产生并发请求", async () => {
    const pendingInfo = deferred<object>(), pendingStatus = deferred<object>();
    const base = rpc.getMockImplementation()!;
    rpc.mockImplementation((method, params) => {
      if (method === "system.info" && calls(method).length > 1) return pendingInfo.promise;
      if (method === "socket.status" && calls(method).length > 1) return pendingStatus.promise;
      return base(method, params);
    });
    render(<I18nProvider><SystemPanel /></I18nProvider>);
    const stop = await screen.findByRole("button", { name: "停止本地服务" });
    const refresh = screen.getByRole("button", { name: "刷新状态" });
    fireEvent.click(refresh);
    expect(refresh).toBeDisabled();
    expect(stop).toBeDisabled();
    fireEvent.click(refresh);
    fireEvent.click(stop);
    expect(calls("system.info")).toHaveLength(2);
    expect(calls("socket.status")).toHaveLength(2);
    expect(calls("socket.stop")).toHaveLength(0);
    await act(async () => pendingInfo.resolve(info));
    expect(refresh).toBeDisabled();
    await act(async () => pendingStatus.resolve({ running: false }));
    expect(refresh).toBeEnabled();
    expect(screen.getByRole("button", { name: "启动本地服务" })).toBeEnabled();
    expect(screen.getByText("已停止")).toBeInTheDocument();
  });

  it("stop 成功后状态刷新失败显示未知并禁用动作，手动刷新可恢复", async () => {
    const base = rpc.getMockImplementation()!;
    rpc.mockImplementation((method, params) => {
      if (method === "socket.stop") return Promise.resolve({ running: false });
      if (method === "socket.status" && calls(method).length === 2) return Promise.reject(new Error("状态读取失败"));
      if (method === "socket.status" && calls(method).length > 2) return Promise.resolve({ running: false });
      return base(method, params);
    });
    render(<I18nProvider><SystemPanel /></I18nProvider>);
    fireEvent.click(await screen.findByRole("button", { name: "停止本地服务" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("状态读取失败");
    expect(calls("socket.stop")).toHaveLength(1);
    expect(screen.getByText(/^—$/)).toBeInTheDocument();
    expect(screen.queryByText("运行中")).not.toBeInTheDocument();
    expect(screen.queryByText("已停止")).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "启动本地服务" })).toBeDisabled();
    fireEvent.click(screen.getByRole("button", { name: "刷新状态" }));
    expect(await screen.findByText("已停止")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "启动本地服务" })).toBeEnabled();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });
});

describe("SettingsPanel 页面回归", () => {
  it.each([
    ["超时（毫秒）", "999"], ["超时（毫秒）", "180001"], ["超时（毫秒）", "1000.5"],
    ["失败重试次数", "-1"], ["失败重试次数", "3"], ["失败重试次数", "1.5"],
  ])("%s 为 %s 时不能测试连接，修正后可用", async (label, value) => {
    await modelSettings();
    const test = screen.getByRole("button", { name: "测试连接" });
    expect(test).toBeEnabled();
    fireEvent.change(screen.getByLabelText(label), { target: { value } });
    expect(test).toBeDisabled();
    fireEvent.click(test);
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(calls("provider.test")).toHaveLength(0);
    fireEvent.change(screen.getByLabelText(label), { target: { value: label === "失败重试次数" ? "1" : "60000" } });
    expect(test).toBeEnabled();
  });

  it("超时和重试上下边界允许测试连接", async () => {
    await modelSettings();
    for (const [timeoutMs, maxRetries] of [[1000, 0], [180000, 2]]) {
      fireEvent.change(screen.getByLabelText("超时（毫秒）"), { target: { value: String(timeoutMs) } });
      fireEvent.change(screen.getByLabelText("失败重试次数"), { target: { value: String(maxRetries) } });
      expect(screen.getByRole("button", { name: "测试连接" })).toBeEnabled();
    }
  });

  it.each(["new-key", "clear"] as const)("新密钥与清除互斥：最后选择 %s 的保存内容一致", async (last) => {
    await modelSettings();
    const key = screen.getByLabelText("API Key · 已保存，留空保留");
    const clear = screen.getByLabelText("清除已保存的密钥");
    if (last === "new-key") {
      fireEvent.click(clear);
      expect(clear).toBeChecked();
      fireEvent.change(key, { target: { value: "audit-new-key" } });
      expect(clear).not.toBeChecked();
      expect(key).toHaveValue("audit-new-key");
    } else {
      fireEvent.change(key, { target: { value: "audit-new-key" } });
      fireEvent.click(clear);
      expect(key).toHaveValue("");
      expect(clear).toBeChecked();
    }
    fireEvent.click(screen.getByRole("button", { name: "保存配置" }));
    await screen.findByText("模型配置已保存");
    expect(rpc).toHaveBeenCalledWith("provider.set", {
      baseUrl: config.baseUrl, model: config.model, timeoutMs: 60000, maxRetries: 1,
      ...(last === "new-key" ? { apiKey: "audit-new-key" } : {}), clearApiKey: last === "clear",
    });
  });

  it("模型保存尚未完成时禁用全部字段，配置重新读取完成后恢复", async () => {
    const saving = deferred<object>(), reloading = deferred<object>();
    const base = rpc.getMockImplementation()!;
    rpc.mockImplementation((method, params) => {
      if (method === "provider.set") return saving.promise;
      if (method === "provider.get" && calls(method).length > 1) return reloading.promise;
      return base(method, params);
    });
    await modelSettings();
    fireEvent.click(screen.getByRole("button", { name: "保存配置" }));
    const fields = ["服务地址（Base URL）", "文本模型", "API Key · 已保存，留空保留", "清除已保存的密钥", "超时（毫秒）", "失败重试次数"];
    for (const label of fields) expect(screen.getByLabelText(label)).toBeDisabled();
    expect(screen.getByRole("button", { name: "保存配置" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "测试连接" })).toBeDisabled();
    await act(async () => saving.resolve({}));
    for (const label of fields) expect(screen.getByLabelText(label)).toBeDisabled();
    await act(async () => reloading.resolve(config));
    expect(screen.getByRole("status")).toHaveTextContent("模型配置已保存");
    for (const label of fields) expect(screen.getByLabelText(label)).toBeEnabled();
    expect(screen.getByRole("button", { name: "测试连接" })).toBeEnabled();
  });

  it("桌面偏好保存期间语言、快捷键和启动选项禁用，完成后恢复", async () => {
    const saving = deferred<object>();
    const base = rpc.getMockImplementation()!;
    rpc.mockImplementation((method, params) => method === "desktop.set" ? saving.promise : base(method, params));
    render(<I18nProvider><SettingsPanel onImported={vi.fn()} /></I18nProvider>);
    const save = screen.getByRole("button", { name: "保存桌面偏好" });
    await waitFor(() => expect(save).toBeEnabled());
    fireEvent.click(save);
    for (const label of ["界面语言", "全局快捷键", "开机启动", "静默启动"]) expect(screen.getByLabelText(label)).toBeDisabled();
    expect(screen.getByRole("button", { name: "恢复默认快捷键" })).toBeDisabled();
    expect(save).toBeDisabled();
    await act(async () => saving.resolve(prefs));
    expect(screen.getByText("桌面偏好已保存")).toHaveAttribute("role", "status");
    for (const label of ["界面语言", "全局快捷键", "开机启动", "静默启动"]) expect(screen.getByLabelText(label)).toBeEnabled();
    expect(save).toBeEnabled();
  });
});

describe("Modal 初始焦点回归", () => {
  it("初始聚焦 dialog，Shift+Tab 移到当前 dialog 的末个可用控件", () => {
    render(<I18nProvider><button>外部操作</button><Modal title="焦点检查" onClose={vi.fn()}>
      <button>保存</button><button disabled>不可用操作</button><section hidden><button>隐藏操作</button></section>
    </Modal></I18nProvider>);
    const dialog = screen.getByRole("dialog", { name: "焦点检查" });
    expect(dialog).toHaveFocus();
    fireEvent.keyDown(dialog, { key: "Tab", shiftKey: true });
    expect(within(dialog).getByRole("button", { name: "保存" })).toHaveFocus();
    fireEvent.keyDown(document.activeElement!, { key: "Tab" });
    expect(within(dialog).getByRole("button", { name: "关闭" })).toHaveFocus();
  });

  it("嵌套 dialog 初始 Shift+Tab 留在内层，关闭后焦点回到触发按钮", () => {
    function Fixture() {
      const [open, setOpen] = useState(false);
      return <Modal title="外层设置" onClose={vi.fn()}>
        <button onClick={() => setOpen(true)}>打开确认</button>
        {open && <Modal title="内层确认" onClose={() => setOpen(false)}><button>确认操作</button></Modal>}
        <button>外层末项</button>
      </Modal>;
    }
    render(<I18nProvider><Fixture /></I18nProvider>);
    const trigger = screen.getByRole("button", { name: "打开确认" });
    trigger.focus();
    fireEvent.click(trigger);
    const inner = screen.getByRole("dialog", { name: "内层确认" });
    expect(inner).toHaveFocus();
    fireEvent.keyDown(inner, { key: "Tab", shiftKey: true });
    expect(within(inner).getByRole("button", { name: "确认操作" })).toHaveFocus();
    fireEvent.click(within(inner).getByRole("button", { name: "关闭" }));
    expect(trigger).toHaveFocus();
  });
  it("异步选择文件后焦点丢到body，关闭内层仍恢复外层dialog", () => {
    function Fixture() {
      const [open, setOpen] = useState(false);
      return <Modal title="外层设置" onClose={vi.fn()}>
        <button onClick={() => { (document.activeElement as HTMLElement)?.blur(); setOpen(true); }}>选择文件</button>
        {open && <Modal title="导入确认" onClose={() => setOpen(false)}><button>确认导入</button></Modal>}
      </Modal>;
    }
    render(<I18nProvider><Fixture /></I18nProvider>);
    const trigger = screen.getByRole("button", { name: "选择文件" });
    trigger.focus();
    fireEvent.click(trigger);
    const inner = screen.getByRole("dialog", { name: "导入确认" });
    fireEvent.keyDown(inner, { key: "Escape" });
    expect(screen.getByRole("dialog", { name: "外层设置" })).toHaveFocus();
  });
});

describe("App 页面回归", () => {
  it("Monaco隐藏查找dialog不阻断CtrlS、CtrlP、右键和CtrlN", async () => {
    const base = rpc.getMockImplementation()!;
    rpc.mockImplementation((method, params) => {
      if (method === "prompts.update") return Promise.resolve({ ...prompt, ...params, revision: 3 });
      if (method === "prompts.create") return Promise.resolve({ ...prompt, ...params, id: "new-audit" });
      return base(method, params);
    });
    render(<App />);
    const card = await screen.findByRole("button", { name: /页面回归提示词/ });
    fireEvent.click(card);
    const hidden = document.createElement("div");
    hidden.setAttribute("role", "dialog");
    hidden.setAttribute("aria-hidden", "true");
    screen.getByLabelText("提示词正文").parentElement!.append(hidden);
    const description = screen.getByLabelText("提示词描述");
    fireEvent.change(description, { target: { value: "查找关闭后的修改" } });
    fireEvent.keyDown(description, { key: "s", ctrlKey: true });
    await waitFor(() => expect(calls("prompts.update")).toHaveLength(1));
    fireEvent.keyDown(description, { key: "p", ctrlKey: true });
    const search = screen.getByRole("combobox", { name: "按名称和描述搜索" });
    await waitFor(() => expect(search).toHaveFocus());
    fireEvent.keyDown(search, { key: "Escape" });
    fireEvent.contextMenu(card, { clientX: 10, clientY: 10 });
    expect(screen.getByRole("menu")).toBeInTheDocument();
    fireEvent.keyDown(document.activeElement!, { key: "Escape" });
    fireEvent.keyDown(description, { key: "n", ctrlKey: true });
    await waitFor(() => expect(calls("prompts.create")).toHaveLength(1));
  });
  it("末页最后一项归档后回到仍然存在的末页", async () => {
    let archived = false;
    const base = rpc.getMockImplementation()!;
    rpc.mockImplementation((method, params) => {
      if (method === "prompts.archive") { archived = true; return Promise.resolve({ ...prompt, archived: true }); }
      if (method === "prompts.list") return Promise.resolve({
        items: params.offset === 100 ? archived ? [] : [{ ...prompt, title: "末页唯一提示词" }]
          : [{ ...prompt, id: "remaining", title: params.offset === 50 ? "合法页提示词" : "首页提示词" }],
        total: archived ? 100 : 101,
      });
      return base(method, params);
    });
    render(<App />);
    await screen.findByRole("button", { name: /首页提示词/ });
    fireEvent.click(screen.getByRole("button", { name: "下一页" }));
    await screen.findByRole("button", { name: /合法页提示词/ });
    fireEvent.click(screen.getByRole("button", { name: "下一页" }));
    fireEvent.click(await screen.findByRole("button", { name: /末页唯一提示词/ }));
    fireEvent.click(screen.getByRole("button", { name: "归档" }));
    expect(await screen.findByRole("button", { name: /合法页提示词/ })).toBeInTheDocument();
    expect(screen.getByText("100 个提示词")).toBeInTheDocument();
    expect(screen.getByText("51–100 / 100")).toBeInTheDocument();
    expect(screen.queryByText("从一个好提示词开始")).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /末页唯一提示词/ })).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "下一页" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "上一页" })).toBeEnabled();
    const listCalls = calls("prompts.list");
    expect(listCalls[listCalls.length - 1]?.[1]).toEqual(expect.objectContaining({ offset: 50 }));
  });

  it("侧栏徽标显示查询总数，切换视图后更新为该视图总数", async () => {
    const base = rpc.getMockImplementation()!;
    rpc.mockImplementation((method, params) => method === "prompts.list"
      ? Promise.resolve({ items: [prompt], total: params.favorite ? 7 : 123 }) : base(method, params));
    render(<App />);
    await screen.findByRole("button", { name: /页面回归提示词/ });
    expect(screen.getByRole("button", { name: /全部提示词/ })).toHaveTextContent("123");
    expect(screen.getByText("123 个提示词")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "我的收藏" }));
    await screen.findByText("7 个提示词");
    expect(screen.getByRole("button", { name: /我的收藏/ })).toHaveTextContent("7");
    expect(screen.getByRole("button", { name: "全部提示词" })).toHaveTextContent(/^全部提示词$/);
  });

  it.each(["create", "rename"] as const)("分类 %s 失败显示在管理 dialog 内，保留输入并可重试", async (operation) => {
    const base = rpc.getMockImplementation()!;
    const method = operation === "create" ? "categories.create" : "categories.rename";
    rpc.mockImplementation((name, params) => name === method
      ? calls(method).length === 1 ? Promise.reject(new Error("分类写入失败")) : Promise.resolve({})
      : base(name, params));
    render(<App />);
    await screen.findByRole("button", { name: /页面回归提示词/ });
    fireEvent.click(screen.getByRole("button", { name: "管理分类" }));
    const dialog = screen.getByRole("dialog", { name: "管理分类" });
    const input = within(dialog).getByLabelText(operation === "create" ? "分类名称" : "重命名 产品");
    fireEvent.change(input, { target: { value: "设计" } });
    const submit = within(dialog).getByRole("button", { name: operation === "create" ? "添加" : "重命名" });
    fireEvent.click(submit);
    expect(await within(dialog).findByRole("alert")).toHaveTextContent("分类写入失败");
    expect(screen.getAllByRole("alert")).toHaveLength(1);
    expect(input).toHaveValue("设计");
    expect(submit).toBeEnabled();
    fireEvent.click(submit);
    await waitFor(() => expect(within(dialog).queryByRole("alert")).not.toBeInTheDocument());
    expect(calls(method)).toHaveLength(2);
  });
  it("分类菜单进入重命名后取消将焦点还给原分类", async () => {
    render(<App />);
    const origin = await screen.findByRole("button", { name: "产品" });
    fireEvent.contextMenu(origin, { clientX: 10, clientY: 10 });
    fireEvent.click(screen.getByRole("menuitem", { name: "重命名" }));
    const dialog = screen.getByRole("dialog", { name: "重命名 · 产品" });
    fireEvent.keyDown(dialog, { key: "Escape" });
    expect(origin).toHaveFocus();
    fireEvent.keyDown(origin, { key: "F10", shiftKey: true });
    expect(screen.getByRole("menu")).toBeInTheDocument();
  });
});

describe("本地服务键盘焦点回归", () => {
  it("busy禁用导致浏览器失焦后，将焦点恢复到启停按钮", async () => {
    const pending = deferred<{ running: boolean }>();
    const base = rpc.getMockImplementation()!;
    rpc.mockImplementation((method, params) => method === "socket.stop" ? pending.promise : base(method, params));
    render(<I18nProvider><SystemPanel /></I18nProvider>);
    const button = await screen.findByRole("button", { name: "停止本地服务" });
    button.focus();
    fireEvent.click(button);
    expect(button).toBeDisabled();
    document.body.tabIndex = -1;
    document.body.focus();
    expect(document.body).toHaveFocus();
    await act(async () => pending.resolve({ running: false }));
    await waitFor(() => expect(button).toBeEnabled());
    expect(button).toHaveFocus();
    document.body.removeAttribute("tabindex");
  });
});

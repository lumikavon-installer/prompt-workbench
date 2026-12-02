import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { App } from "./App";

const native = vi.hoisted(() => ({
  invoke: vi.fn(),
  listeners: new Map<string, (event: { payload: unknown }) => void>(),
  unlisten: vi.fn(),
  minimize: vi.fn(), toggleMaximize: vi.fn(), close: vi.fn(),
  startDragging: vi.fn(), isMaximized: vi.fn(), onResized: vi.fn(),
  destroy: vi.fn(), writeText: vi.fn(),
}));
vi.mock("@tauri-apps/api/core", () => ({ invoke: native.invoke }));
vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async (event: string, callback: (event: { payload: unknown }) => void) => {
    native.listeners.set(event, callback);
    return native.unlisten;
  }),
}));
vi.mock("@tauri-apps/api/window", () => ({ getCurrentWindow: () => native }));
const preferences = {
  locale: "zh-CN", globalShortcut: "Alt+Shift+P", autoStart: false,
  silentStart: false, shortcutError: null, autoStartError: null, trayAvailable: true,
};
const prompt = {
  id: "p1", title: "产品评审助手", body: "分析 {{主题}}", description: "中文内容保持不变",
  category: "产品", scene: "text", tags: ["评审"], favorite: false, archived: false,
  revision: 1, created_at: "2026-10-17T00:00:00Z", updated_at: "2026-10-17T00:00:00Z",
};
function emit(name: string, payload: unknown = null) {
  act(() => native.listeners.get(name)?.({ payload }));
}
beforeEach(() => {
  localStorage.clear();
  vi.clearAllMocks();
  native.listeners.clear();
  native.writeText.mockResolvedValue(undefined);
  Object.defineProperty(navigator, "clipboard", { value: { writeText: native.writeText }, configurable: true });
  Object.defineProperty(window, "__TAURI_INTERNALS__", { value: {}, configurable: true });
  native.isMaximized.mockResolvedValue(false);
  native.onResized.mockResolvedValue(native.unlisten);
  for (const method of [native.minimize, native.toggleMaximize, native.close, native.startDragging]) method.mockResolvedValue(undefined);
  native.invoke.mockImplementation(async (_command, { method, params }) => {
    if (method === "settings.get" || method === "desktop.get") return preferences;
    if (method === "desktop.set") return { ...preferences, ...params };
    if (method === "prompts.list") return { items: [prompt], total: 1 };
    if (method === "categories.list") return { items: ["产品"] };
    if (method === "prompts.touch") return prompt;
    if (method === "prompts.create") return { ...prompt, ...params, id: "new-prompt" };
    return {};
  });
});
async function edit() {
  fireEvent.click(await screen.findByRole("button", { name: /产品评审助手/ }));
  fireEvent.change(screen.getByLabelText("提示词正文"), { target: { value: "未保存的正文" } });
}
const exited = () => native.invoke.mock.calls.some((call) => call[1].method === "desktop.exit");
describe("native desktop integration", () => {
  it("restores the selected list layout", async () => {
    const first = render(<App />);
    await screen.findByRole("button", { name: /产品评审助手/ });
    fireEvent.click(screen.getByRole("button", { name: "网格视图" }));
    expect(screen.getByRole("button", { name: "网格视图" })).toHaveAttribute("aria-pressed", "true");
    first.unmount();
    render(<App />);
    await screen.findByRole("button", { name: /产品评审助手/ });
    expect(screen.getByRole("button", { name: "网格视图" })).toHaveAttribute("aria-pressed", "true");
    expect(document.querySelector(".prompt-list")).toHaveClass("grid-view");
  });
  it("loads the persisted English locale without translating user content", async () => {
    const base = native.invoke.getMockImplementation()!;
    native.invoke.mockImplementation(async (command, args) => args.method === "settings.get"
      ? { ...preferences, locale: "en" } : base(command, args));
    const first = render(<App />);
    expect(await screen.findByRole("button", { name: /New prompt/ })).toBeEnabled();
    fireEvent.click(await screen.findByRole("button", { name: /产品评审助手/ }));
    expect(screen.getByLabelText("Prompt body")).toHaveValue("分析 {{主题}}");
    expect(screen.getByLabelText("Prompt title")).toHaveValue("产品评审助手");
    expect(document.documentElement.lang).toBe("en");
    expect(document.title).toBe("prompt");
    first.unmount();
    render(<App />);
    expect(await screen.findByRole("button", { name: /New prompt/ })).toBeInTheDocument();
    expect(native.invoke.mock.calls.filter((call) => call[1].method === "settings.get")).toHaveLength(2);
  });
  it("updates UI from native preference events while preserving dirty prompt contents", async () => {
    render(<App />);
    await edit();
    emit("preferences-changed", { ...preferences, locale: "en" });
    expect(screen.getByLabelText("Prompt body")).toHaveValue("未保存的正文");
    expect(screen.getByText("● Unsaved changes")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Close to tray" })).toBeEnabled();
    emit("preferences-changed", preferences);
    expect(screen.getByLabelText("提示词正文")).toHaveValue("未保存的正文");
  });
  it("does not overwrite a newer preference event with a delayed settings response", async () => {
    const base = native.invoke.getMockImplementation()!;
    let resolve!: (value: typeof preferences) => void;
    native.invoke.mockImplementation((command, args) => args.method === "settings.get"
      ? new Promise((done) => { resolve = done; }) : base(command, args));
    render(<App />);
    emit("preferences-changed", { ...preferences, locale: "en" });
    await act(async () => resolve(preferences));
    expect(screen.getByRole("button", { name: /New prompt/ })).toBeInTheDocument();
  });
  it("closes to tray through native close without destroying or discarding dirty edits", async () => {
    render(<App />);
    await edit();
    fireEvent.click(screen.getByRole("button", { name: "关闭到托盘" }));
    await waitFor(() => expect(native.close).toHaveBeenCalledOnce());
    expect(native.destroy).not.toHaveBeenCalled();
    expect(exited()).toBe(false);
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(screen.getByLabelText("提示词正文")).toHaveValue("未保存的正文");
    fireEvent.click(screen.getByRole("button", { name: /新建提示词/ }));
    expect(screen.getByRole("dialog", { name: "放弃未保存的修改？" })).toBeInTheDocument();
  });
  it("cancels dirty tray exit, then exits only after explicit confirmation", async () => {
    render(<App />);
    await edit();
    emit("exit-requested");
    expect(screen.getByRole("dialog", { name: "退出并放弃未保存的修改？" })).toBeInTheDocument();
    expect(exited()).toBe(false);
    fireEvent.click(screen.getByRole("button", { name: "取消" }));
    expect(exited()).toBe(false);
    expect(screen.getByLabelText("提示词正文")).toHaveValue("未保存的正文");
    emit("exit-requested");
    fireEvent.click(screen.getByRole("button", { name: "确认" }));
    await waitFor(() => expect(native.invoke).toHaveBeenCalledWith("rpc", { method: "desktop.exit", params: {} }));
    expect(native.destroy).not.toHaveBeenCalled();
  });
  it("exits immediately when no edits are dirty and removes native subscriptions", async () => {
    const view = render(<App />);
    emit("exit-requested");
    await waitFor(() => expect(exited()).toBe(true));
    await act(async () => {});
    view.unmount();
    expect(native.unlisten).toHaveBeenCalledTimes(3);
  });
  it("minimizes, maximizes, restores, and refreshes state on native resize", async () => {
    render(<App />);
    fireEvent.click(screen.getByRole("button", { name: "最小化" }));
    await waitFor(() => expect(native.minimize).toHaveBeenCalledOnce());
    await waitFor(() => expect(native.onResized).toHaveBeenCalledOnce());
    native.isMaximized.mockResolvedValue(true);
    fireEvent.click(screen.getByRole("button", { name: "最大化" }));
    expect(await screen.findByRole("button", { name: "还原窗口" })).toBeInTheDocument();
    native.isMaximized.mockResolvedValue(false);
    fireEvent.click(screen.getByRole("button", { name: "还原窗口" }));
    expect(await screen.findByRole("button", { name: "最大化" })).toBeInTheDocument();
    expect(native.toggleMaximize).toHaveBeenCalledTimes(2);
    native.isMaximized.mockResolvedValue(true);
    act(() => native.onResized.mock.calls[0][0]());
    expect(await screen.findByRole("button", { name: "还原窗口" })).toBeInTheDocument();
  });
  it("drags only the titlebar background and reports native control failures", async () => {
    const { container } = render(<App />);
    const bar = container.querySelector(".topbar")!;
    fireEvent.mouseDown(bar, { button: 0, detail: 1 });
    expect(native.startDragging).toHaveBeenCalledOnce();
    fireEvent.mouseDown(screen.getByRole("button", { name: "最小化" }), { button: 0, detail: 1 });
    expect(native.startDragging).toHaveBeenCalledOnce();
    fireEvent.doubleClick(bar);
    expect(native.toggleMaximize).toHaveBeenCalledOnce();
    native.minimize.mockRejectedValueOnce("native window unavailable");
    fireEvent.click(screen.getByRole("button", { name: "最小化" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("native window unavailable");
  });
  it("creates a prompt with Ctrl+N and prevents the native new-window action", async () => {
    render(<App />);
    const dispatched = fireEvent.keyDown(window, { key: "n", ctrlKey: true });
    expect(dispatched).toBe(false);
    await waitFor(() => expect(native.invoke).toHaveBeenCalledWith("rpc", {
      method: "prompts.create",
      params: expect.objectContaining({ title: "未命名提示词", body: "", scene: "text" }),
    }));
    expect(await screen.findByLabelText("提示词标题")).toHaveValue("未命名提示词");
    expect(screen.getByRole("button", { name: /新建提示词/ })).toHaveAttribute("aria-keyshortcuts", "Control+n Meta+n");
  });
  it("guards Ctrl+N with unsaved edits and creates only after confirmation", async () => {
    render(<App />);
    await edit();
    fireEvent.keyDown(window, { key: "n", ctrlKey: true });
    expect(screen.getByRole("dialog", { name: "放弃未保存的修改？" })).toBeInTheDocument();
    expect(native.invoke.mock.calls.some((call) => call[1].method === "prompts.create")).toBe(false);
    fireEvent.click(screen.getByRole("button", { name: "取消" }));
    expect(screen.getByLabelText("提示词正文")).toHaveValue("未保存的正文");
    fireEvent.keyDown(window, { key: "n", ctrlKey: true });
    fireEvent.click(screen.getByRole("button", { name: "确认" }));
    await waitFor(() => expect(native.invoke.mock.calls.filter((call) => call[1].method === "prompts.create")).toHaveLength(1));
  });
  it("opens global quick search with Ctrl+P without printing or discarding a draft", async () => {
    render(<App />);
    await edit();
    const search = screen.getByRole("textbox", { name: "搜索提示词" }) as HTMLInputElement;
    fireEvent.change(search, { target: { value: "existing query" } });
    const body = screen.getByLabelText("提示词正文");
    body.focus();
    expect(fireEvent.keyDown(body, { key: "p", ctrlKey: true })).toBe(false);
    const dialog = screen.getByRole("dialog", { name: "全局快速搜索" });
    const quickSearch = within(dialog).getByRole("combobox", { name: "按名称和描述搜索" });
    await waitFor(() => expect(quickSearch).toHaveFocus());
    expect(search).toHaveValue("existing query");
    expect(body).toHaveValue("未保存的正文");
    expect(native.invoke.mock.calls.some((call) => ["prompts.create", "prompts.update"].includes(call[1].method))).toBe(false);
    fireEvent.change(quickSearch, { target: { value: "new query" } });
    await waitFor(() => expect(native.invoke).toHaveBeenCalledWith("rpc", {
      method: "prompts.list", params: {
        query: "new query", search_fields: "title_description", include_archived: true,
        limit: 50, offset: 0, sort: "updated",
      },
    }));
    fireEvent.keyDown(quickSearch, { key: "Escape" });
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(body).toHaveFocus();
  });
  it("uses the latest category and scene when creating by keyboard", async () => {
    render(<App />);
    fireEvent.click(await screen.findByRole("button", { name: "产品" }));
    fireEvent.change(screen.getByRole("combobox", { name: "场景筛选" }), { target: { value: "image" } });
    fireEvent.keyDown(window, { key: "n", ctrlKey: true });
    await waitFor(() => expect(native.invoke).toHaveBeenCalledWith("rpc", {
      method: "prompts.create", params: expect.objectContaining({ category: "产品", scene: "image" }),
    }));
  });
  it("keeps shortcuts from acting behind a modal", async () => {
    render(<App />);
    fireEvent.click(screen.getByRole("button", { name: "管理分类" }));
    const dialog = screen.getByRole("dialog");
    expect(dialog).toHaveFocus();
    fireEvent.keyDown(dialog, { key: "p", ctrlKey: true });
    fireEvent.keyDown(dialog, { key: "n", ctrlKey: true });
    expect(dialog).toHaveFocus();
    expect(native.invoke.mock.calls.some((call) => call[1].method === "prompts.create")).toBe(false);
  });
  it("ignores key repetition, IME composition and extra modifiers", () => {
    render(<App />);
    for (const event of [
      { key: "n", ctrlKey: true, repeat: true },
      { key: "n", ctrlKey: true, isComposing: true },
      { key: "n", ctrlKey: true, shiftKey: true },
      { key: "n", ctrlKey: true, altKey: true },
      { key: "n" },
    ]) fireEvent.keyDown(window, event);
    expect(native.invoke.mock.calls.some((call) => call[1].method === "prompts.create")).toBe(false);
  });
  it("supports Command shortcuts and removes the keyboard listener on unmount", async () => {
    const view = render(<App />);
    fireEvent.keyDown(window, { key: "p", metaKey: true });
    const quickSearch = screen.getByRole("combobox", { name: "按名称和描述搜索" });
    await waitFor(() => expect(quickSearch).toHaveFocus());
    fireEvent.keyDown(quickSearch, { key: "Escape" });
    fireEvent.keyDown(window, { key: "n", metaKey: true });
    await waitFor(() => expect(native.invoke.mock.calls.filter((call) => call[1].method === "prompts.create")).toHaveLength(1));
    view.unmount();
    expect(fireEvent.keyDown(window, { key: "n", ctrlKey: true })).toBe(true);
    expect(native.invoke.mock.calls.filter((call) => call[1].method === "prompts.create")).toHaveLength(1);
  });
  it("uses the exit confirmation path when closing with close-to-tray disabled", async () => {
    render(<App />);
    await edit();
    emit("preferences-changed", { ...preferences, closeToTray: false });
    fireEvent.click(screen.getByRole("button", { name: "关闭" }));
    await waitFor(() => expect(native.close).toHaveBeenCalledOnce());
    emit("exit-requested");
    expect(screen.getByRole("dialog", { name: "退出并放弃未保存的修改？" })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "取消" }));
    expect(exited()).toBe(false);
    expect(screen.getByLabelText("提示词正文")).toHaveValue("未保存的正文");
  });
  it("searches across filters, navigates results and confirms before replacing dirty edits", async () => {
    const base = native.invoke.getMockImplementation()!;
    const archived = { ...prompt, id: "archived-result", title: "其他分类的归档提示词", category: "写作", archived: true };
    native.invoke.mockImplementation(async (command, args) => args.method === "prompts.list" && args.params.include_archived
      ? { items: [prompt, archived], total: 2 } : base(command, args));
    render(<App />);
    await edit();
    fireEvent.click(screen.getByRole("button", { name: "产品" }));
    fireEvent.change(screen.getByRole("combobox", { name: "场景筛选" }), { target: { value: "image" } });
    fireEvent.keyDown(screen.getByLabelText("提示词正文"), { key: "p", ctrlKey: true });
    const search = screen.getByRole("combobox", { name: "按名称和描述搜索" });
    await screen.findByRole("option", { name: /其他分类的归档提示词/ });
    const listCall = native.invoke.mock.calls.find((call) => call[1].params.include_archived)?.[1].params;
    expect(listCall).not.toHaveProperty("category");
    expect(listCall).not.toHaveProperty("scene");
    fireEvent.keyDown(search, { key: "ArrowDown" });
    expect(screen.getByRole("option", { name: /其他分类的归档提示词/ })).toHaveAttribute("aria-selected", "true");
    fireEvent.keyDown(search, { key: "Enter", ctrlKey: true });
    expect(screen.getByRole("dialog", { name: "放弃未保存的修改？" })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "取消" }));
    expect(screen.getByLabelText("提示词正文")).toHaveValue("未保存的正文");
    fireEvent.keyDown(window, { key: "p", ctrlKey: true });
    await screen.findByRole("option", { name: /其他分类的归档提示词/ });
    fireEvent.click(screen.getByRole("option", { name: /其他分类的归档提示词/ }));
    fireEvent.click(screen.getByRole("button", { name: "确认" }));
    expect(screen.getByLabelText("提示词标题")).toHaveValue(archived.title);
  });
  it("copies the saved prompt body with Enter without replacing dirty edits and hides the toast after 3 seconds", async () => {
    render(<App />);
    await edit();
    fireEvent.keyDown(window, { key: "p", ctrlKey: true });
    await screen.findByRole("option", { name: /产品评审助手/ });
    vi.useFakeTimers();
    try {
      await act(async () => fireEvent.keyDown(screen.getByRole("combobox", { name: "按名称和描述搜索" }), { key: "Enter" }));
      expect(native.writeText).toHaveBeenCalledExactlyOnceWith(prompt.body);
      expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
      expect(screen.getByLabelText("提示词正文")).toHaveValue("未保存的正文");
      expect(screen.getByRole("status")).toHaveTextContent("已复制「产品评审助手」的正文");
      act(() => vi.advanceTimersByTime(2999));
      expect(screen.getByRole("status")).toHaveTextContent("已复制");
      act(() => vi.advanceTimersByTime(1));
      expect(screen.queryByRole("status")).not.toBeInTheDocument();
    } finally { vi.useRealTimers(); }
  });
  it("reports clipboard failures and keeps quick search available for retry", async () => {
    native.writeText.mockRejectedValueOnce(new Error("clipboard denied"));
    render(<App />);
    fireEvent.keyDown(window, { key: "p", ctrlKey: true });
    await screen.findByRole("option", { name: /产品评审助手/ });
    const search = screen.getByRole("combobox", { name: "按名称和描述搜索" });
    fireEvent.keyDown(search, { key: "Enter" });
    expect(await screen.findByText(/复制失败，请重试/)).toBeInTheDocument();
    expect(screen.getByRole("dialog", { name: "全局快速搜索" })).toBeInTheDocument();
    fireEvent.keyDown(search, { key: "Enter" });
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    expect(screen.getByRole("status")).toHaveTextContent("已复制");
  });
  it("starts a fresh three-second toast lifetime after another copy of the same prompt", async () => {
    render(<App />);
    fireEvent.keyDown(window, { key: "p", ctrlKey: true });
    await screen.findByRole("option", { name: /产品评审助手/ });
    vi.useFakeTimers();
    try {
      const copy = async () => {
        await act(async () => fireEvent.keyDown(screen.getByRole("combobox", { name: "按名称和描述搜索" }), { key: "Enter" }));
      };
      await copy();
      act(() => vi.advanceTimersByTime(2000));
      fireEvent.keyDown(window, { key: "p", ctrlKey: true });
      await act(async () => vi.advanceTimersByTimeAsync(150));
      await copy();
      act(() => vi.advanceTimersByTime(2999));
      expect(document.querySelector(".toast")).toHaveTextContent("已复制");
      act(() => vi.advanceTimersByTime(1));
      expect(document.querySelector(".toast")).not.toBeInTheDocument();
      expect(native.writeText).toHaveBeenCalledTimes(2);
    } finally { vi.useRealTimers(); }
  });
  it("suppresses duplicate clipboard writes while a copy is pending", async () => {
    let finish!: () => void;
    native.writeText.mockImplementationOnce(() => new Promise<void>((resolve) => { finish = resolve; }));
    render(<App />);
    fireEvent.keyDown(window, { key: "p", ctrlKey: true });
    await screen.findByRole("option", { name: /产品评审助手/ });
    const search = screen.getByRole("combobox", { name: "按名称和描述搜索" });
    fireEvent.keyDown(search, { key: "Enter" });
    fireEvent.keyDown(search, { key: "Enter" });
    expect(native.writeText).toHaveBeenCalledTimes(1);
    await act(async () => finish());
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(document.querySelector(".toast")).toHaveTextContent("已复制");
  });
  it("does not intercept host-browser shortcuts in preview mode", () => {
    delete (window as any).__TAURI_INTERNALS__;
    render(<App />);
    expect(fireEvent.keyDown(window, { key: "n", ctrlKey: true })).toBe(true);
    expect(fireEvent.keyDown(window, { key: "p", ctrlKey: true })).toBe(true);
    expect(native.invoke).not.toHaveBeenCalled();
  });
});

import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { ContextMenu } from "./ContextMenu";
import { App } from "./App";
import type { Prompt } from "./types";
const { invoke } = vi.hoisted(() => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ invoke }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async () => () => {}) }));
vi.mock("@tauri-apps/api/window", () => ({ getCurrentWindow: () => ({
  minimize: vi.fn(), toggleMaximize: vi.fn(), close: vi.fn(), startDragging: vi.fn(),
  isMaximized: vi.fn(async () => false), onResized: vi.fn(async () => () => {}),
}) }));
const a: Prompt = { id: "a", title: "Alpha 用户标题", body: "Alpha body", description: "", category: "甲分类", scene: "text", tags: [], favorite: false, archived: false, revision: 3, created_at: "", updated_at: "" };
const b: Prompt = { ...a, id: "b", title: "Beta 用户标题", body: "Beta body", category: "乙分类", revision: 8 };
let records: Prompt[];
const calls = (method: string) => invoke.mock.calls.filter((call) => call[1].method === method);
const card = (title: string) => screen.getByRole("button", { name: new RegExp(title) });
async function start() { render(<App />); await screen.findByRole("button", { name: /Alpha 用户标题/ }); }
function context(title = b.title) { fireEvent.contextMenu(card(title), { clientX: 300, clientY: 200 }); }
function action(name: string) { fireEvent.click(screen.getByRole("menuitem", { name })); }
function draft() {
  fireEvent.click(card(a.title));
  fireEvent.change(screen.getByLabelText("提示词正文"), { target: { value: "do not lose this draft" } });
}
beforeEach(() => {
  localStorage.clear();
  Object.defineProperty(window, "__TAURI_INTERNALS__", { value: {}, configurable: true });
  records = [a, b];
  invoke.mockReset();
  invoke.mockImplementation(async (_command, { method, params }) => {
    if (method === "settings.get") return { locale: "zh-CN" };
    if (method === "prompts.list") return { items: records, total: records.length };
    if (method === "categories.list") return { items: ["甲分类", "乙分类"] };
    if (method === "prompts.get") return records.find((p) => p.id === params.id);
    if (method === "prompts.duplicate") return { ...b, id: "copy", title: "副本" };
    if (method === "prompts.update") return { ...records.find((p) => p.id === params.id), ...params, revision: params.revision + 1 };
    return {};
  });
});
describe("context menu IPC", () => {
  it.each([
    ["收藏", "prompts.update", { favorite: true }],
    ["创建副本", "prompts.duplicate", {}],
    ["归档", "prompts.archive", {}],
  ])("%s targets the right-clicked card with its revision", async (label, method, extra) => {
    await start();
    fireEvent.click(card(a.title));
    context();
    expect(screen.getByLabelText("提示词标题")).toHaveValue(a.title);
    expect(screen.getByRole("menu")).toHaveAccessibleName(`提示词操作 · ${b.title}`);
    action(label);
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("rpc", { method, params: { id: "b", revision: 8, ...extra } }));
    expect(screen.queryByRole("menu")).not.toBeInTheDocument();
    if (method !== "prompts.duplicate") expect(screen.getByLabelText("提示词标题")).toHaveValue(a.title);
  });
  it.each([["取消收藏", "prompts.update", { favorite: false }], ["取消归档", "prompts.restore", {}]])("supports %s", async (label, method, extra) => {
    records = [a, { ...b, favorite: true, archived: true }];
    await start(); context(); action(label);
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("rpc", { method, params: { id: "b", revision: 8, ...extra } }));
  });
  it("opening alone never selects; opening an item guards dirty navigation", async () => {
    await start(); draft(); context();
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(screen.getByLabelText("提示词正文")).toHaveValue("do not lose this draft");
    action("打开提示词");
    fireEvent.click(screen.getByRole("button", { name: "取消" }));
    expect(screen.getByLabelText("提示词正文")).toHaveValue("do not lose this draft");
    context(); action("打开提示词");
    fireEvent.click(screen.getByRole("button", { name: "确认" }));
    expect(screen.getByLabelText("提示词标题")).toHaveValue(b.title);
    expect(invoke).toHaveBeenCalledWith("rpc", { method: "prompts.touch", params: { id: "b" } });
  });
  it.each(["收藏", "归档", "创建副本"])("guards selected dirty %s without mutating on cancel", async (label) => {
    await start(); draft(); context(a.title); action(label);
    expect(screen.getByRole("dialog", { name: "放弃未保存的修改？" })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "取消" }));
    expect(calls("prompts.update")).toHaveLength(0);
    expect(calls("prompts.archive")).toHaveLength(0);
    expect(calls("prompts.duplicate")).toHaveLength(0);
    expect(screen.getByLabelText("提示词正文")).toHaveValue("do not lose this draft");
  });
  it.each(["收藏", "归档", "删除提示词"])("unselected %s preserves the unrelated dirty editor", async (label) => {
    await start(); draft(); context(); action(label);
    if (label === "删除提示词") fireEvent.click(screen.getByRole("button", { name: "确认" }));
    await waitFor(() => expect(calls(label === "收藏" ? "prompts.update" : label === "归档" ? "prompts.archive" : "prompts.delete")).toHaveLength(1));
    expect(screen.getByLabelText("提示词正文")).toHaveValue("do not lose this draft");
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });
  it("deletion always confirms, cancellation and RPC failure retain dirty state", async () => {
    await start(); draft(); context(a.title); action("删除提示词");
    expect(calls("prompts.delete")).toHaveLength(0);
    fireEvent.click(screen.getByRole("button", { name: "取消" }));
    expect(screen.getByLabelText("提示词正文")).toHaveValue("do not lose this draft");
    const base = invoke.getMockImplementation()!;
    invoke.mockImplementation(async (command, args) => {
      if (args.method === "prompts.delete") throw "stale revision";
      return base(command, args);
    });
    context(a.title); action("删除提示词");
    fireEvent.click(screen.getByRole("button", { name: "确认" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("stale revision");
    expect(invoke).toHaveBeenCalledWith("rpc", { method: "prompts.delete", params: { id: "a", revision: 3 } });
    expect(screen.getByLabelText("提示词正文")).toHaveValue("do not lose this draft");
    context(); action("打开提示词");
    expect(screen.getByRole("dialog", { name: "放弃未保存的修改？" })).toBeInTheDocument();
  });
  it("shows category rename failures inside the rename dialog and retains input", async () => {
    const base = invoke.getMockImplementation()!;
    invoke.mockImplementation(async (command, args) => {
      if (args.method === "categories.rename") throw "Category name already exists";
      return base(command, args);
    });
    await start();
    fireEvent.contextMenu(screen.getByRole("button", { name: "乙分类" }));
    action("重命名");
    fireEvent.change(screen.getByLabelText("分类名称"), { target: { value: "甲分类" } });
    fireEvent.click(screen.getByRole("button", { name: "重命名" }));
    const alert = await screen.findByRole("alert");
    expect(alert.closest('[role="dialog"]')).toHaveAccessibleName("重命名 · 乙分类");
    expect(alert).toHaveTextContent("Category name already exists");
    expect(screen.getByLabelText("分类名称")).toHaveValue("甲分类");
  });
  it("does not overwrite edits typed after a selected mutation starts", async () => {
    let resolve!: (value: Prompt) => void;
    const base = invoke.getMockImplementation()!;
    invoke.mockImplementation((command, args) => args.method === "prompts.update" ? new Promise<Prompt>((done) => { resolve = done; }) : base(command, args));
    await start(); fireEvent.click(card(a.title)); context(a.title); action("收藏");
    fireEvent.change(screen.getByLabelText("提示词正文"), { target: { value: "typed during request" } });
    await act(async () => resolve({ ...a, favorite: true, revision: 4 }));
    expect(screen.getByLabelText("提示词正文")).toHaveValue("typed during request");
    invoke.mockImplementation(base);
    fireEvent.click(screen.getByRole("button", { name: /保存修改/ }));
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("rpc", { method: "prompts.update", params: expect.objectContaining({ id: a.id, body: "typed during request", favorite: true, revision: 4 }) }));
  });
  it("duplicate protects even an unrelated dirty selection", async () => {
    await start(); draft(); context(); action("创建副本");
    expect(calls("prompts.duplicate")).toHaveLength(0);
    fireEvent.click(screen.getByRole("button", { name: "确认" }));
    await waitFor(() => expect(screen.getByLabelText("提示词标题")).toHaveValue("副本"));
  });
  it("rebases a dirty prompt after its category is deleted so the draft can still be saved", async () => {
    const base = invoke.getMockImplementation()!;
    invoke.mockImplementation(async (command, args) => {
      if (args.method === "categories.delete") { records = records.map((record) => record.id === a.id ? { ...record, category: "", revision: 4 } : record); return {}; }
      return base(command, args);
    });
    await start(); draft();
    fireEvent.contextMenu(screen.getByRole("button", { name: a.category }));
    action("删除");
    fireEvent.click(screen.getByRole("button", { name: "确认" }));
    await waitFor(() => expect(screen.getByLabelText("所属分类")).toHaveValue(""));
    expect(screen.getByLabelText("提示词正文")).toHaveValue("do not lose this draft");
    fireEvent.click(screen.getByRole("button", { name: /保存修改/ }));
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("rpc", { method: "prompts.update", params: expect.objectContaining({ id: a.id, category: "", body: "do not lose this draft", revision: 4 }) }));
  });
  it("filters, renames using a real form, and confirms category deletion while retaining prompts", async () => {
    await start(); draft();
    const category = () => screen.getByRole("button", { name: "乙分类" });
    fireEvent.contextMenu(category()); action("筛选此分类");
    expect(category()).toHaveClass("active");
    fireEvent.contextMenu(category()); action("重命名");
    fireEvent.change(screen.getByLabelText("分类名称"), { target: { value: "用户自定名" } });
    fireEvent.click(screen.getByRole("button", { name: "重命名" }));
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("rpc", { method: "categories.rename", params: { name: "乙分类", new_name: "用户自定名" } }));
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    fireEvent.contextMenu(category()); action("删除");
    expect(screen.getByRole("dialog")).toHaveTextContent("分类下的提示词将保留并移至未分类。");
    fireEvent.click(screen.getByRole("button", { name: "取消" }));
    expect(calls("categories.delete")).toHaveLength(0);
    fireEvent.contextMenu(category()); action("删除"); fireEvent.click(screen.getByRole("button", { name: "确认" }));
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("rpc", { method: "categories.delete", params: { name: "乙分类" } }));
    expect(calls("prompts.delete")).toHaveLength(0);
    expect(screen.getByLabelText("提示词正文")).toHaveValue("do not lose this draft");
  });
  it("suppresses native menus everywhere, but leaves clipboard shortcuts alone", async () => {
    await start();
    expect(fireEvent.contextMenu(document.body)).toBe(false);
    expect(fireEvent.contextMenu(screen.getByLabelText("搜索提示词"))).toBe(false);
    context();
    expect(fireEvent.keyDown(window, { key: "c", ctrlKey: true })).toBe(true);
    fireEvent.keyDown(window, { key: "n", ctrlKey: true });
    fireEvent.keyDown(window, { key: "p", ctrlKey: true });
    expect(calls("prompts.create")).toHaveLength(0);
    expect(screen.getByRole("menu")).toBeInTheDocument();
  });
  it("right-click retargeting does not swallow the next menu action", async () => {
    await start(); context(a.title);
    fireEvent(card(b.title), new MouseEvent("pointerdown", { button: 2, bubbles: true }));
    context(b.title); action("收藏");
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("rpc", { method: "prompts.update", params: { id: "b", revision: 8, favorite: true } }));
  });
  it.each(["ContextMenu", "F10"])("opens focused row via %s, Escape restores origin", async (key) => {
    await start(); const origin = card(b.title); origin.focus();
    fireEvent.keyDown(origin, { key, shiftKey: key === "F10" });
    expect(screen.getByRole("menu")).toBeInTheDocument();
    fireEvent.keyDown(window, { key: "Escape" });
    expect(origin).toHaveFocus();
    expect(screen.queryByRole("menu")).not.toBeInTheDocument();
  });
});
describe("reusable portal menu", () => {
  it("clamps measured edges, navigates keyboard and invokes only on Enter", () => {
    const origin = document.createElement("button"); document.body.append(origin);
    const close = vi.fn(), first = vi.fn(), last = vi.fn();
    const bounds = vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockReturnValue({ width: 180, height: 120 } as DOMRect);
    const { unmount } = render(<ContextMenu x={window.innerWidth - 1} y={window.innerHeight - 1} origin={origin} label="操作 · 用户名" onClose={close}
      actions={[{ label: "First", action: first }, { label: "Last", action: last }]} />);
    const menu = screen.getByRole("menu");
    expect(menu.parentElement).toBe(document.body);
    expect(menu).toHaveStyle({ left: `${window.innerWidth - 184}px`, top: `${window.innerHeight - 124}px` });
    expect(first).not.toHaveBeenCalled();
    fireEvent.keyDown(window, { key: "End" }); expect(screen.getByRole("menuitem", { name: "Last" })).toHaveFocus();
    fireEvent.keyDown(window, { key: "Home" }); expect(screen.getByRole("menuitem", { name: "First" })).toHaveFocus();
    fireEvent.keyDown(window, { key: "ArrowUp" }); expect(screen.getByRole("menuitem", { name: "Last" })).toHaveFocus();
    fireEvent.keyDown(window, { key: "ArrowDown" });
    fireEvent.keyDown(window, { key: "Enter" });
    expect(first).toHaveBeenCalledOnce(); expect(last).not.toHaveBeenCalled(); expect(close).toHaveBeenCalled();
    unmount(); origin.remove(); bounds.mockRestore();
  });
  it.each(["blur", "resize", "scroll"])("dismisses on %s without action", (event) => {
    const close = vi.fn(), action = vi.fn();
    render(<ContextMenu x={10} y={10} origin={document.body} label="Menu" onClose={close} actions={[{ label: "Delete", action }]} />);
    fireEvent(event === "scroll" ? document : window, new Event(event));
    expect(close).toHaveBeenCalledOnce(); expect(action).not.toHaveBeenCalled();
  });
  it("keeps scroll inside a long menu open", () => {
    const close = vi.fn();
    render(<ContextMenu x={10} y={10} origin={document.body} label="Menu" onClose={close} actions={[{ label: "Delete", action: vi.fn() }]} />);
    fireEvent.scroll(screen.getByRole("menu"));
    expect(close).not.toHaveBeenCalled();
  });
  it("consumes outside pointer and its click so destructive controls cannot click through", () => {
    const close = vi.fn(), outside = vi.fn(), action = vi.fn();
    render(<><button onClick={outside}>Outside delete</button><ContextMenu x={10} y={10} origin={document.body} label="Menu" onClose={close} actions={[{ label: "Delete", action }]} /></>);
    const target = screen.getByRole("button", { name: "Outside delete" });
    fireEvent(target, new MouseEvent("pointerdown", { button: 0, bubbles: true, cancelable: true })); fireEvent.click(target);
    expect(close).toHaveBeenCalledOnce(); expect(outside).not.toHaveBeenCalled(); expect(action).not.toHaveBeenCalled();
  });
});

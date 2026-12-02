import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { QuickSearch } from "./QuickSearch";
import type { Prompt } from "./types";

const rpc = vi.hoisted(() => vi.fn());
vi.mock("./api", () => ({ rpc, errorText: (error: Error) => error.message }));
const prompt: Prompt = {
  id: "p1", title: "报告助手", description: "整理每周进展", body: "正文",
  category: "工作", scene: "text", tags: [], favorite: false, archived: false,
  revision: 1, created_at: "", updated_at: "",
};
beforeEach(() => {
  rpc.mockReset();
  rpc.mockResolvedValue({ items: [prompt], total: 1 });
});
describe("quick search requests", () => {
  it("ignores an older response after a newer query finishes", async () => {
    let resolveOld!: (result: object) => void;
    rpc.mockImplementation((_method, params) => params.query === "old"
      ? new Promise((resolve) => { resolveOld = resolve; })
      : Promise.resolve({ items: [prompt], total: 1 }));
    render(<QuickSearch onClose={vi.fn()} onOpen={vi.fn()} onCopy={vi.fn()} />);
    const search = screen.getByRole("combobox");
    fireEvent.change(search, { target: { value: "old" } });
    await waitFor(() => expect(resolveOld).toBeTypeOf("function"));
    fireEvent.change(search, { target: { value: "报告" } });
    await screen.findByRole("option", { name: /报告助手/ });
    await act(async () => resolveOld({ items: [{ ...prompt, id: "old", title: "过期结果" }], total: 1 }));
    expect(screen.queryByRole("option", { name: /过期结果/ })).not.toBeInTheDocument();
    expect(screen.getByRole("option", { name: /报告助手/ })).toBeInTheDocument();
  });
  it("shows failures, retries and disables opening while results are loading", async () => {
    const onOpen = vi.fn(), onCopy = vi.fn();
    rpc.mockRejectedValueOnce(new Error("service unavailable"));
    render(<QuickSearch onClose={vi.fn()} onOpen={onOpen} onCopy={onCopy} />);
    fireEvent.keyDown(screen.getByRole("combobox"), { key: "Enter" });
    expect(onOpen).not.toHaveBeenCalled();
    expect(onCopy).not.toHaveBeenCalled();
    expect(await screen.findByRole("alert")).toHaveTextContent("service unavailable");
    fireEvent.click(screen.getByRole("button", { name: "重试" }));
    await screen.findByRole("option", { name: /报告助手/ });
    fireEvent.keyDown(screen.getByRole("combobox"), { key: "Enter" });
    expect(onCopy).toHaveBeenCalledWith(prompt);
    expect(onOpen).not.toHaveBeenCalled();
  });
  it("paginates the entire library and resets to page one when the query changes", async () => {
    rpc.mockResolvedValue({ items: [prompt], total: 51 });
    render(<QuickSearch onClose={vi.fn()} onOpen={vi.fn()} onCopy={vi.fn()} />);
    fireEvent.click(await screen.findByRole("button", { name: "下一页" }));
    await waitFor(() => expect(rpc).toHaveBeenCalledWith("prompts.list", expect.objectContaining({ offset: 50, include_archived: true })));
    await screen.findByText("51–51 / 51");
    expect(screen.getByRole("button", { name: "下一页" })).toBeDisabled();
    fireEvent.change(screen.getByRole("combobox"), { target: { value: "新查询" } });
    await waitFor(() => expect(rpc).toHaveBeenCalledWith("prompts.list", expect.objectContaining({ query: "新查询", offset: 0 })));
  });
  it("copies with Enter, opens with Ctrl/Command+Enter, and ignores composition and repeats", async () => {
    const onOpen = vi.fn(), onCopy = vi.fn();
    render(<QuickSearch onClose={vi.fn()} onOpen={onOpen} onCopy={onCopy} />);
    await screen.findByRole("option", { name: /报告助手/ });
    const search = screen.getByRole("combobox");
    for (const event of [{ isComposing: true }, { repeat: true }, { altKey: true }, { shiftKey: true }]) {
      fireEvent.keyDown(search, { key: "Enter", ...event });
    }
    expect(onCopy).not.toHaveBeenCalled();
    expect(onOpen).not.toHaveBeenCalled();
    fireEvent.keyDown(search, { key: "Enter" });
    expect(onCopy).toHaveBeenCalledExactlyOnceWith(prompt);
    fireEvent.keyDown(search, { key: "Enter", ctrlKey: true });
    fireEvent.keyDown(search, { key: "Enter", metaKey: true });
    expect(onOpen).toHaveBeenCalledTimes(2);
    expect(onOpen).toHaveBeenLastCalledWith(prompt);
    expect(onCopy).toHaveBeenCalledTimes(1);
  });
  it("copies or opens the focused result with the same shortcuts as the search input", async () => {
    const second = { ...prompt, id: "p2", title: "第二个结果" };
    rpc.mockResolvedValue({ items: [prompt, second], total: 2 });
    const onOpen = vi.fn(), onCopy = vi.fn();
    render(<QuickSearch onClose={vi.fn()} onOpen={onOpen} onCopy={onCopy} />);
    const result = await screen.findByRole("option", { name: /第二个结果/ });
    result.focus();
    expect(fireEvent.keyDown(result, { key: "Enter" })).toBe(false);
    expect(onCopy).toHaveBeenCalledExactlyOnceWith(second);
    expect(onOpen).not.toHaveBeenCalled();
    fireEvent.keyDown(result, { key: "Enter", ctrlKey: true });
    expect(onOpen).toHaveBeenCalledExactlyOnceWith(second);
    fireEvent.keyDown(result, { key: "ArrowUp" });
    expect(screen.getByRole("combobox")).toHaveFocus();
    expect(screen.getByRole("option", { name: /报告助手/ })).toHaveAttribute("aria-selected", "true");
  });
  it("does not copy while the IME reports composition through keyCode 229", async () => {
    const onCopy = vi.fn();
    render(<QuickSearch onClose={vi.fn()} onOpen={vi.fn()} onCopy={onCopy} />);
    await screen.findByRole("option", { name: /报告助手/ });
    fireEvent.keyDown(screen.getByRole("combobox"), { key: "Enter", keyCode: 229 });
    expect(onCopy).not.toHaveBeenCalled();
  });
});

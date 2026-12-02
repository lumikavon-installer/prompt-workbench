import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { PromptOptimizer } from "./PromptOptimizer";

const mocks = vi.hoisted(() => ({ rpc: vi.fn() }));
vi.mock("./api", () => ({ rpc: mocks.rpc, errorText: (error: Error) => error.message }));
const original = "请分析 {{主题}}，不要编造数据。";
const optimized = "请分析 {{主题}}。以要点列出结论及依据，不要编造数据。";
const config = { baseUrl: "https://model.example/v1", model: "text-model" };
beforeEach(() => {
  vi.clearAllMocks();
  mocks.rpc.mockImplementation(async (method: string, params: { prompt: string }) => {
    if (method === "provider.get") return config;
    if (method === "provider.optimize_draft") return { original: params.prompt, prompt: optimized, model: config.model };
    return {};
  });
});
describe("prompt body optimization", () => {
  it("does not send empty prompts and starts directly from the optimize button", async () => {
    const props = { onApply: vi.fn(), onError: vi.fn() };
    const view = render(<PromptOptimizer body="  " {...props} />);
    expect(screen.getByRole("button", { name: "优化提示词" })).toBeDisabled();
    expect(mocks.rpc).not.toHaveBeenCalled();
    view.rerender(<PromptOptimizer body={original} {...props} />);
    fireEvent.click(screen.getByRole("button", { name: "优化提示词" }));
    expect(mocks.rpc).toHaveBeenCalledWith("provider.optimize_draft", { prompt: original, consent: true });
    await screen.findByRole("dialog", { name: "预览优化后的提示词" });
    expect(screen.queryByRole("dialog", { name: "优化当前正文？" })).not.toBeInTheDocument();
    expect(screen.queryByRole("checkbox")).not.toBeInTheDocument();
    expect(mocks.rpc).not.toHaveBeenCalledWith("provider.get");
  });

  it("optimizes the captured unsaved body with the text model and applies only after preview", async () => {
    const onApply = vi.fn(), onError = vi.fn();
    render(<PromptOptimizer body={original} onApply={onApply} onError={onError} />);
    fireEvent.click(screen.getByRole("button", { name: "优化提示词" }));
    const preview = await screen.findByRole("dialog", { name: "预览优化后的提示词" });
    expect(mocks.rpc).toHaveBeenCalledWith("provider.optimize_draft", { prompt: original, consent: true });
    expect(within(preview).getByLabelText("原始正文")).toHaveValue(original);
    expect(within(preview).getByLabelText("优化后的正文")).toHaveValue(optimized);
    expect(within(preview).getByLabelText("优化后的正文")).toHaveAttribute("readonly");
    expect(onApply).not.toHaveBeenCalled();
    fireEvent.click(within(preview).getByRole("button", { name: "采纳到正文" }));
    expect(onApply).toHaveBeenCalledExactlyOnceWith(optimized);
    expect(mocks.rpc.mock.calls.some(([method]) => method === "prompts.update")).toBe(false);
  });

  it("blocks overwriting edits made during generation and suppresses duplicate requests", async () => {
    let finish!: (value: object) => void;
    const base = mocks.rpc.getMockImplementation()!;
    mocks.rpc.mockImplementation((method, params) => method === "provider.optimize_draft" ? new Promise((resolve) => { finish = resolve; }) : base(method, params));
    const onApply = vi.fn(), onError = vi.fn();
    const view = render(<PromptOptimizer body={original} onApply={onApply} onError={onError} />);
    fireEvent.click(screen.getByRole("button", { name: "优化提示词" }));
    view.rerender(<PromptOptimizer body="更新后的草稿" onApply={onApply} onError={onError} />);
    const busy = screen.getByRole("button", { name: "正在优化…" });
    expect(busy).toBeDisabled();
    fireEvent.click(busy);
    expect(mocks.rpc.mock.calls.filter(([method]) => method === "provider.optimize_draft")).toHaveLength(1);
    await act(async () => finish({ original, prompt: optimized, model: config.model }));
    const preview = await screen.findByRole("dialog", { name: "预览优化后的提示词" });
    expect(within(preview).getByRole("alert")).toHaveTextContent("正文已在生成期间修改");
    expect(within(preview).getByRole("button", { name: "采纳到正文" })).toBeDisabled();
    fireEvent.click(within(preview).getByRole("button", { name: "放弃建议" }));
    expect(onApply).not.toHaveBeenCalled();
    expect(mocks.rpc).toHaveBeenCalledWith("provider.optimize_draft", { prompt: original, consent: true });
  });

  it("retains the original after service failure and allows retry", async () => {
    const base = mocks.rpc.getMockImplementation()!;
    mocks.rpc.mockImplementation((method, params) => method === "provider.optimize_draft" ? Promise.reject(new Error("PROVIDER_NOT_CONFIGURED")) : base(method, params));
    const onApply = vi.fn(), onError = vi.fn();
    render(<PromptOptimizer body={original} onApply={onApply} onError={onError} />);
    fireEvent.click(screen.getByRole("button", { name: "优化提示词" }));
    await waitFor(() => expect(onError).toHaveBeenLastCalledWith("PROVIDER_NOT_CONFIGURED"));
    expect(screen.getByRole("button", { name: "优化提示词" })).toBeEnabled();
    expect(onApply).not.toHaveBeenCalled();
    expect(screen.queryByRole("dialog", { name: "预览优化后的提示词" })).not.toBeInTheDocument();
  });

  it("ignores late results after navigating away", async () => {
    let finish!: (value: object) => void;
    const base = mocks.rpc.getMockImplementation()!;
    mocks.rpc.mockImplementation((method, params) => method === "provider.optimize_draft" ? new Promise((resolve) => { finish = resolve; }) : base(method, params));
    const onApply = vi.fn(), onError = vi.fn();
    const view = render(<PromptOptimizer body={original} onApply={onApply} onError={onError} />);
    fireEvent.click(screen.getByRole("button", { name: "优化提示词" }));
    view.unmount();
    await act(async () => finish({ original, prompt: optimized, model: config.model }));
    expect(onApply).not.toHaveBeenCalled();
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });
});

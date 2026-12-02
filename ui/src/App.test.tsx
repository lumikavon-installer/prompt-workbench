import { act, render, screen, fireEvent, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { App } from "./App";
import type { Prompt } from "./types";
const { invoke } = vi.hoisted(() => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ invoke }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async () => () => {}) }));
vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => ({
    minimize: vi.fn(async () => {}),
    toggleMaximize: vi.fn(async () => {}),
    close: vi.fn(async () => {}),
    startDragging: vi.fn(async () => {}),
    isMaximized: vi.fn(async () => false),
    onResized: vi.fn(async () => () => {}),
  }),
}));
const prompt: Prompt = {
  id: "p1",
  title: "产品评审助手",
  body: "分析 {{主题}}",
  description: "一份可靠的产品评审",
  category: "产品",
  scene: "text",
  tags: ["评审"],
  favorite: false,
  archived: false,
  created_at: "2026-10-17T00:00:00Z",
  updated_at: "2026-10-17T00:00:00Z",
  revision: 1,
};
beforeEach(() => {
  Object.defineProperty(window, "__TAURI_INTERNALS__", {
    value: {},
    configurable: true,
  });
  invoke.mockReset();
  invoke.mockImplementation(async (_command, { method, params }) => {
    if (method === "settings.get" || method === "desktop.get")
      return { locale: "zh-CN", globalShortcut: "Alt+Shift+P", autoStart: false, silentStart: false, shortcutError: null, autoStartError: null, trayAvailable: true };
    if (method === "desktop.set") return params;
    if (method === "provider.get")
      return {
        baseUrl: "https://example.test/v1",
        model: "test-model",
        imageModel: "test-image",
      };
    if (method === "prompts.list") return { items: [prompt], total: 1 };
    if (method === "categories.list") return { items: ["产品"] };
    if (method === "prompts.update")
      return { ...prompt, ...params, revision: 2 };
    if (method === "render")
      return { text: "分析 测试", missing: [], variables: ["主题"] };
    if (method === "prompts.touch") return prompt;
    if (method === "versions.list" || method === "debug.list")
      return { items: [] };
    if (method === "provider.debug")
      return { kind: "text", text: "模型结果", model: "test" };
    return {};
  });
});
describe("desktop shell", () => {
  it("explains desktop requirement without fake storage", () => {
    delete (window as any).__TAURI_INTERNALS__;
    render(<App />);
    expect(screen.getByText("请打开桌面工作台")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /新建提示词/ })).toBeDisabled();
    expect(invoke).not.toHaveBeenCalled();
  });
  it("loads prompts and persists changes using revision", async () => {
    render(<App />);
    fireEvent.click(
      await screen.findByRole("button", { name: /产品评审助手/ }),
    );
    fireEvent.change(screen.getByLabelText("提示词标题"), {
      target: { value: "新标题" },
    });
    fireEvent.click(screen.getByRole("button", { name: /保存修改/ }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("rpc", {
        method: "prompts.update",
        params: expect.objectContaining({
          id: "p1",
          title: "新标题",
          revision: 1,
        }),
      }),
    );
    expect(await screen.findByText(/已保存到本地/)).toBeInTheDocument();
  });
  it("guards navigation away from unsaved edits", async () => {
    render(<App />);
    fireEvent.click(
      await screen.findByRole("button", { name: /产品评审助手/ }),
    );
    fireEvent.change(screen.getByLabelText("提示词正文"), {
      target: { value: "改动" },
    });
    fireEvent.click(screen.getByRole("button", { name: /新建提示词/ }));
    expect(
      screen.getByRole("dialog", { name: "放弃未保存的修改？" }),
    ).toBeInTheDocument();
    expect(
      invoke.mock.calls.some((c) => c[1].method === "prompts.create"),
    ).toBe(false);
    fireEvent.click(screen.getByRole("button", { name: "取消" }));
    expect(screen.getByLabelText("提示词正文")).toHaveValue("改动");
  });
  it("only exposes editing and history without the legacy debug and optimization tabs", async () => {
    render(<App />);
    fireEvent.click(await screen.findByRole("button", { name: /产品评审助手/ }));
    expect(screen.getAllByRole("tab").map((tab) => tab.textContent)).toEqual(["编辑提示词", "版本与记录"]);
    for (const name of ["变量与调试", "优化建议"]) expect(screen.queryByRole("tab", { name })).not.toBeInTheDocument();
    for (const name of ["插入变量", "调用模型", "本地格式整理", "使用模型优化", "撤销上次优化"]) expect(screen.queryByRole("button", { name })).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("tab", { name: "版本与记录" }));
    await screen.findByText("暂无版本记录");
    expect(invoke.mock.calls.some((call) => ["render", "debug.run", "provider.debug", "provider.optimize", "optimize", "optimization.apply", "optimization.undo"].includes(call[1].method))).toBe(false);
  });
  it("surfaces real RPC failure and retries", async () => {
    const base = invoke.getMockImplementation()!;
    let failed = false;
    invoke.mockImplementation(async (command, args) => {
      if (args.method === "prompts.list" && !failed) {
        failed = true;
        throw "数据库暂时不可用";
      }
      return base(command, args);
    });
    render(<App />);
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "数据库暂时不可用",
    );
    fireEvent.click(screen.getByRole("button", { name: "重试" }));
    expect(
      await screen.findByRole("button", { name: /产品评审助手/ }),
    ).toBeInTheDocument();
  });
  it("sends archive and permanent deletion with revision guards", async () => {
    render(<App />);
    fireEvent.click(
      await screen.findByRole("button", { name: /产品评审助手/ }),
    );
    fireEvent.click(screen.getByRole("button", { name: "归档" }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("rpc", {
        method: "prompts.archive",
        params: { id: "p1", revision: 1 },
      }),
    );
    fireEvent.click(
      await screen.findByRole("button", { name: /产品评审助手/ }),
    );
    fireEvent.click(screen.getByRole("button", { name: "删除提示词" }));
    expect(
      invoke.mock.calls.some((c) => c[1].method === "prompts.delete"),
    ).toBe(false);
    fireEvent.click(screen.getByRole("button", { name: "确认" }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("rpc", {
        method: "prompts.delete",
        params: { id: "p1", revision: 1 },
      }),
    );
  });
  it("pages on demand without loading the whole collection", async () => {
    const base = invoke.getMockImplementation()!;
    invoke.mockImplementation(async (command, args) =>
      args.method === "prompts.list"
        ? { items: [prompt], total: 1234 }
        : base(command, args),
    );
    render(<App />);
    await screen.findByRole("button", { name: /产品评审助手/ });
    expect(
      invoke.mock.calls.filter((c) => c[1].method === "prompts.list"),
    ).toHaveLength(1);
    fireEvent.click(screen.getByRole("button", { name: "下一页" }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("rpc", {
        method: "prompts.list",
        params: expect.objectContaining({ limit: 50, offset: 50 }),
      }),
    );
  });
  it("optimizes unsaved body text, previews it, and saves only after explicit adoption", async () => {
    const base = invoke.getMockImplementation()!;
    invoke.mockImplementation((command, args) => args.method === "provider.optimize_draft"
      ? Promise.resolve({ original: args.params.prompt, prompt: "请按要点分析 {{主题}}。", model: "test-model" }) : base(command, args));
    render(<App />);
    fireEvent.click(await screen.findByRole("button", { name: /产品评审助手/ }));
    fireEvent.change(screen.getByLabelText("提示词正文"), { target: { value: "草稿 {{主题}}" } });
    fireEvent.click(screen.getByRole("button", { name: "优化提示词" }));
    await screen.findByRole("dialog", { name: "预览优化后的提示词" });
    expect(screen.getByLabelText("提示词正文")).toHaveValue("草稿 {{主题}}");
    expect(invoke).toHaveBeenCalledWith("rpc", { method: "provider.optimize_draft", params: { prompt: "草稿 {{主题}}", consent: true } });
    expect(invoke.mock.calls.some((call) => call[1].method === "prompts.update")).toBe(false);
    fireEvent.click(screen.getByRole("button", { name: "采纳到正文" }));
    expect(screen.getByLabelText("提示词正文")).toHaveValue("请按要点分析 {{主题}}。");
    fireEvent.click(screen.getByRole("button", { name: /保存修改/ }));
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("rpc", { method: "prompts.update", params: expect.objectContaining({ body: "请按要点分析 {{主题}}。", revision: 1 }) }));
  });
  it("saves a body edit with Ctrl+S and preserves the prompt revision guard", async () => {
    render(<App />);
    fireEvent.click(await screen.findByRole("button", { name: /产品评审助手/ }));
    const body = screen.getByLabelText("提示词正文");
    fireEvent.change(body, { target: { value: "# 任务\n分析新的内容" } });
    fireEvent.keyDown(body, { key: "s", ctrlKey: true });
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("rpc", {
      method: "prompts.update", params: expect.objectContaining({ id: "p1", body: "# 任务\n分析新的内容", revision: 1 }),
    }));
  });
  it("opens detailed model history with stored parameters and output", async () => {
    const base = invoke.getMockImplementation()!;
    invoke.mockImplementation(async (command, args) => {
      if (args.method === "debug.list")
        return {
          items: [
            { id: "run-1", mode: "provider", created_at: prompt.created_at },
          ],
        };
      if (args.method === "debug.get")
        return {
          id: "run-1",
          mode: "provider",
          prompt_revision: 1,
          rendered: "历史正文",
          parameters: { execution: { temperature: 0.7 } },
          result: { text: "历史模型输出", model: "test" },
        };
      return base(command, args);
    });
    render(<App />);
    fireEvent.click(
      await screen.findByRole("button", { name: /产品评审助手/ }),
    );
    fireEvent.click(screen.getByRole("tab", { name: "版本与记录" }));
    fireEvent.click(await screen.findByRole("button", { name: /模型调试/ }));
    expect(await screen.findByText("历史模型输出")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "再次运行当前模板" })).not.toBeInTheDocument();
    expect(
      invoke.mock.calls.some((c) => c[1].method === "provider.debug"),
    ).toBe(false);
  });
  it.each(["请求期间继续输入", prompt.body])("keeps newer edits including reverting to the original body: %s", async (newBody) => {
    const base = invoke.getMockImplementation()!;
    let finish!: (value: Prompt) => void;
    let pending = true;
    invoke.mockImplementation((command, args) => {
      if (args.method === "prompts.update" && pending) { pending = false; return new Promise((resolve) => { finish = resolve; }); }
      return base(command, args);
    });
    render(<App />);
    fireEvent.click(await screen.findByRole("button", { name: /产品评审助手/ }));
    fireEvent.change(screen.getByLabelText("提示词正文"), { target: { value: "已提交的快照" } });
    fireEvent.click(screen.getByRole("button", { name: /保存修改/ }));
    fireEvent.change(screen.getByLabelText("提示词正文"), { target: { value: newBody } });
    fireEvent.change(screen.getByLabelText("提示词标题"), { target: { value: "请求后新标题" } });
    fireEvent.change(screen.getByLabelText("标签 · 用逗号分隔"), { target: { value: "新的标签" } });
    await act(async () => finish({ ...prompt, body: "已提交的快照", revision: 2 }));
    expect(screen.getByLabelText("提示词正文")).toHaveValue(newBody);
    expect(screen.getByLabelText("提示词标题")).toHaveValue("请求后新标题");
    expect(screen.getByLabelText("标签 · 用逗号分隔")).toHaveValue("新的标签");
    expect(screen.getByText("● 有未保存的修改")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: /保存修改/ }));
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("rpc", { method: "prompts.update", params: expect.objectContaining({ body: newBody, title: "请求后新标题", tags: ["新的标签"], revision: 2 }) }));
  });
  it("keeps local edits after revision conflict", async () => {
    const base = invoke.getMockImplementation()!;
    invoke.mockImplementation(async (command, args) => {
      if (args.method === "prompts.update")
        throw { code: "CONFLICT", message: "Revision changed" };
      return base(command, args);
    });
    render(<App />);
    fireEvent.click(
      await screen.findByRole("button", { name: /产品评审助手/ }),
    );
    fireEvent.change(screen.getByLabelText("提示词正文"), {
      target: { value: "保留我的修改" },
    });
    fireEvent.click(screen.getByRole("button", { name: /保存修改/ }));
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "Revision changed",
    );
    expect(screen.getByLabelText("提示词正文")).toHaveValue("保留我的修改");
    expect(screen.getByText("● 有未保存的修改")).toBeInTheDocument();
  });
  it("paginates version summaries and fetches a full snapshot only on selection", async () => {
    const base = invoke.getMockImplementation()!;
    invoke.mockImplementation(async (command, args) => {
      if (args.method === "versions.list")
        return {
          items: [
            {
              id: "v-old",
              revision: args.params.offset ? 1 : 5,
              created_at: prompt.created_at,
            },
          ],
          total: 151,
        };
      if (args.method === "versions.get")
        return {
          id: "v-old",
          revision: 1,
          snapshot: { body: "旧版本完整正文" },
          created_at: prompt.created_at,
        };
      return base(command, args);
    });
    render(<App />);
    fireEvent.click(
      await screen.findByRole("button", { name: /产品评审助手/ }),
    );
    fireEvent.click(screen.getByRole("tab", { name: "版本与记录" }));
    await screen.findByRole("button", { name: /版本 5/ });
    expect(invoke.mock.calls.some((c) => c[1].method === "versions.get")).toBe(
      false,
    );
    fireEvent.click(screen.getByRole("button", { name: "版本下一页" }));
    fireEvent.click(await screen.findByRole("button", { name: /版本 1/ }));
    expect(await screen.findByText("旧版本完整正文")).toBeInTheDocument();
    expect(invoke).toHaveBeenCalledWith("rpc", {
      method: "versions.list",
      params: { id: "p1", limit: 50, offset: 50 },
    });
    expect(invoke).toHaveBeenCalledWith("rpc", {
      method: "versions.get",
      params: { id: "p1", version_id: "v-old" },
    });
  });
  it("paginates debug history independently", async () => {
    const base = invoke.getMockImplementation()!;
    invoke.mockImplementation(async (command, args) =>
      args.method === "debug.list"
        ? { items: [], total: 201 }
        : base(command, args),
    );
    render(<App />);
    fireEvent.click(
      await screen.findByRole("button", { name: /产品评审助手/ }),
    );
    fireEvent.click(screen.getByRole("tab", { name: "版本与记录" }));
    fireEvent.click(await screen.findByRole("button", { name: "调试下一页" }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("rpc", {
        method: "debug.list",
        params: { id: "p1", limit: 50, offset: 50 },
      }),
    );
  });
  it("renders malformed imported debug results without crashing", async () => {
    const base = invoke.getMockImplementation()!;
    invoke.mockImplementation(async (command, args) => {
      if (args.method === "debug.list")
        return {
          items: [
            {
              id: "bad-import",
              mode: "provider",
              created_at: prompt.created_at,
            },
          ],
          total: 1,
        };
      if (args.method === "debug.get")
        return {
          id: "bad-import",
          mode: "provider",
          rendered: { bad: true },
          prompt_revision: { bad: true },
          result: { text: { bad: true }, model: { bad: true }, images: {} },
          error: { message: { bad: true } },
        };
      return base(command, args);
    });
    render(<App />);
    fireEvent.click(
      await screen.findByRole("button", { name: /产品评审助手/ }),
    );
    fireEvent.click(screen.getByRole("tab", { name: "版本与记录" }));
    fireEvent.click(await screen.findByRole("button", { name: /模型调试/ }));
    expect(
      await screen.findByText("图片记录格式无效，已阻止加载"),
    ).toBeInTheDocument();
    expect(screen.getByText("记录正文格式无效")).toBeInTheDocument();
    expect(screen.queryByRole("img")).not.toBeInTheDocument();
  });
});

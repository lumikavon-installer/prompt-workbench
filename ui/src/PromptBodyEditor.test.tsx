import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { PromptBodyEditor } from "./PromptBodyEditor";

vi.unmock("./PromptBodyEditor");
const runtime = vi.hoisted(() => ({ models: [] as any[], views: [] as any[] }));
vi.mock("./monaco", () => ({
  monaco: {
    KeyMod: { CtrlCmd: 2048 }, KeyCode: { KeyS: 49 },
    editor: {
      createModel: vi.fn((value: string) => {
        const model = { value, getFullModelRange: () => ({}), dispose: vi.fn() };
        runtime.models.push(model);
        return model;
      }),
      create: vi.fn((host: HTMLElement, options: any) => {
        const input = document.createElement("textarea");
        const model = options.model;
        let change = () => {};
        let save = () => {};
        const update = (next: any) => {
          if (next.ariaLabel !== undefined) input.setAttribute("aria-label", next.ariaLabel);
          if (next.readOnly !== undefined) input.readOnly = next.readOnly;
        };
        update(options);
        input.value = model.value;
        input.addEventListener("change", () => { model.value = input.value; change(); });
        input.addEventListener("keydown", (event) => {
          if ((event.ctrlKey || event.metaKey) && event.key === "s") { event.preventDefault(); save(); }
        });
        host.append(input);
        const view = {
          getValue: () => model.value,
          getModel: () => model,
          pushUndoStop: vi.fn(),
          executeEdits: (_source: string, edits: { text: string }[]) => { model.value = edits[0].text; input.value = model.value; change(); return true; },
          setValue: (value: string) => { model.value = value; input.value = value; change(); },
          onDidChangeModelContent: (callback: () => void) => { change = callback; return { dispose: vi.fn() }; },
          addCommand: (_key: number, callback: () => void) => { save = callback; },
          updateOptions: update,
          dispose: vi.fn(() => input.remove()),
        };
        runtime.views.push(view);
        return view;
      }),
    },
  },
}));

beforeEach(() => { vi.clearAllMocks(); runtime.models.length = 0; runtime.views.length = 0; });

describe("Monaco prompt body wrapper", () => {
  it("keeps edits, external values and locale changes in sync without echoing or recreating the model", async () => {
    const onChange = vi.fn(), onSave = vi.fn();
    const props = { label: "提示词正文", value: "# 角色\n中文 {{主题}}", onChange, onSave };
    const view = render(<PromptBodyEditor {...props} />);
    const body = await screen.findByRole("textbox", { name: "提示词正文" });
    expect(body).toHaveValue(props.value);
    fireEvent.change(body, { target: { value: "新的正文" } });
    expect(onChange).toHaveBeenLastCalledWith("新的正文");
    onChange.mockClear();
    view.rerender(<PromptBodyEditor {...props} label="Prompt body" value="外部更新" />);
    expect(screen.getByRole("textbox", { name: "Prompt body" })).toHaveValue("外部更新");
    expect(onChange).not.toHaveBeenCalled();
    expect(runtime.models).toHaveLength(1);
    fireEvent.keyDown(body, { key: "s", ctrlKey: true });
    expect(onSave).toHaveBeenCalledOnce();
    view.unmount();
    expect(runtime.views[0].dispose).toHaveBeenCalledOnce();
    expect(runtime.models[0].dispose).toHaveBeenCalledOnce();
  });

  it("displays history as read-only and cannot change or save a prompt", async () => {
    const onChange = vi.fn(), onSave = vi.fn();
    render(<PromptBodyEditor label="历史版本" value="历史正文" readOnly onChange={onChange} onSave={onSave} />);
    const body = await screen.findByRole("textbox", { name: "历史版本" });
    expect(body).toHaveValue("历史正文");
    expect(body).toHaveAttribute("readonly");
    fireEvent.change(body, { target: { value: "不应提交" } });
    fireEvent.keyDown(body, { key: "s", ctrlKey: true });
    expect(onChange).not.toHaveBeenCalled();
    expect(onSave).not.toHaveBeenCalled();
  });

  it("does not create a model when navigation unmounts it before lazy loading finishes", async () => {
    const view = render(<PromptBodyEditor label="正文" value="保留在父组件的草稿" />);
    view.unmount();
    await act(async () => {});
    expect(runtime.models).toHaveLength(0);
    expect(runtime.views).toHaveLength(0);
  });

  it("can retry a failed editor initialization with the original body", async () => {
    const { monaco } = await import("./monaco");
    vi.mocked(monaco.editor.create).mockImplementationOnce(() => { throw new Error("initialization failed"); });
    render(<PromptBodyEditor label="提示词正文" value="不能丢失的草稿" />);
    expect(await screen.findByRole("alert")).toHaveTextContent("initialization failed");
    fireEvent.click(screen.getByRole("button", { name: "重试" }));
    expect(await screen.findByRole("textbox", { name: "提示词正文" })).toHaveValue("不能丢失的草稿");
    await waitFor(() => expect(runtime.models[0].dispose).toHaveBeenCalledOnce());
  });
});

import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { SettingsPanel } from "./SettingsPanel";
import { ProviderConsent } from "./ProviderConsent";
import { I18nProvider } from "./i18n";
const mocks = vi.hoisted(() => ({ rpc: vi.fn(), open: vi.fn(), save: vi.fn(), preferencesChanged: (_value: { payload: object }) => {} }));
vi.mock("./api", () => ({ rpc: mocks.rpc, isDesktop: () => true, errorText: (e: Error) => e.message }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async (name, callback) => { if (name === "preferences-changed") mocks.preferencesChanged = callback; return () => {}; }) }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: mocks.open, save: mocks.save }));
vi.mock("./SystemPanel", () => ({ SystemPanel: () => null }));
const prefs = { locale: "zh-CN", globalShortcut: "Alt+Shift+P", autoStart: false, silentStart: false, trayAvailable: true };
const config = { baseUrl: "https://example.com/v1", model: "my-model", imageModel: "", timeoutMs: 60000, maxRetries: 1, configured: true, hasApiKey: true };
function mount() { return render(<I18nProvider><SettingsPanel onImported={vi.fn()} /></I18nProvider>); }
beforeEach(() => {
  vi.clearAllMocks();
  mocks.rpc.mockImplementation(async (method: string, params: object) => {
    if (method === "settings.get" || method === "desktop.get") return prefs;
    if (method === "desktop.set") return { ...prefs, ...params };
    if (method === "provider.get") return config;
    return {};
  });
});
describe("settings preferences", () => {
  it("refreshes clean synced fields while preserving open desktop and model drafts", async () => {
    mount();
    await waitFor(() => expect(screen.getByRole("button", { name: "保存桌面偏好" })).toBeEnabled());
    await screen.findByDisplayValue(config.baseUrl);
    fireEvent.change(screen.getByLabelText("全局快捷键"), { target: { value: "Ctrl+Shift+K" } });
    fireEvent.click(screen.getByRole("tab", { name: "模型服务" }));
    fireEvent.change(screen.getByLabelText("文本模型"), { target: { value: "draft-model" } });
    act(() => mocks.preferencesChanged({ payload: { ...prefs, silentStart: true, timeoutMs: 12000, maxRetries: 2 } }));
    expect(screen.getByLabelText("超时（毫秒）")).toHaveValue(12000);
    expect(screen.getByLabelText("文本模型")).toHaveValue("draft-model");
    fireEvent.click(screen.getByRole("tab", { name: "桌面偏好" }));
    expect(screen.getByLabelText("全局快捷键")).toHaveValue("Ctrl+Shift+K");
    expect(screen.getByLabelText("静默启动")).toBeChecked();
  });
  it("only reads on mount, changes locale immediately, saves a strict desktop payload", async () => {
    mount();
    await screen.findByDisplayValue(config.baseUrl);
    expect(mocks.rpc.mock.calls.some(([method]) => method.endsWith(".set"))).toBe(false);
    expect(screen.getByLabelText("开机启动")).not.toBeChecked();
    expect(screen.getByLabelText("静默启动")).not.toBeChecked();
    fireEvent.change(screen.getByLabelText("界面语言"), { target: { value: "en" } });
    await screen.findByRole("tab", { name: "Desktop preferences" });
    expect(mocks.rpc).toHaveBeenCalledWith("desktop.set", { locale: "en" });
    fireEvent.change(screen.getByLabelText("Global shortcut"), { target: { value: "Ctrl+Shift+P" } });
    fireEvent.click(screen.getByRole("button", { name: "Restore default shortcut" }));
    fireEvent.click(screen.getByRole("button", { name: "Save desktop preferences" }));
    await waitFor(() => expect(mocks.rpc).toHaveBeenCalledWith("desktop.set", { globalShortcut: "Alt+Shift+P", autoStart: false, silentStart: false, closeToTray: true }));
  });
  it("saves close-to-tray changes and preserves them when switching tabs", async () => {
    mount();
    await waitFor(() => expect(screen.getByRole("button", { name: "保存桌面偏好" })).toBeEnabled());
    const closeToTray = screen.getByRole("checkbox", { name: "关闭到托盘" });
    expect(closeToTray).toBeChecked();
    fireEvent.click(closeToTray);
    fireEvent.click(screen.getByRole("tab", { name: "模型服务" }));
    fireEvent.click(screen.getByRole("tab", { name: "桌面偏好" }));
    expect(closeToTray).not.toBeChecked();
    fireEvent.click(screen.getByRole("button", { name: "保存桌面偏好" }));
    await waitFor(() => expect(mocks.rpc).toHaveBeenCalledWith("desktop.set", {
      globalShortcut: "Alt+Shift+P", autoStart: false, silentStart: false, closeToTray: false,
    }));
  });
  it("shows runtime failures and plaintext config location without reading a key", async () => {
    const implementation = mocks.rpc.getMockImplementation()!;
    mocks.rpc.mockImplementation((method, params) => method === "desktop.get"
      ? Promise.resolve({ ...prefs, shortcutError: "shortcut conflict", autoStartError: "startup denied", trayError: "tray failed", presentationError: "title failed", trayAvailable: false })
      : implementation(method, params));
    mount();
    expect(await screen.findByText("shortcut conflict")).toBeInTheDocument();
    for (const text of ["startup denied", "tray failed", "title failed"]) expect(screen.getByText(text)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("tab", { name: "模型服务" }));
    expect(screen.getByText("~/.config/ai.yml")).toBeInTheDocument();
    expect(screen.getByLabelText("API Key · 已保存，留空保留")).toHaveValue("");
  });
  it("saves text model settings without an image model field", async () => {
    mount();
    await screen.findByDisplayValue(config.baseUrl);
    fireEvent.click(screen.getByRole("tab", { name: "模型服务" }));
    expect(screen.queryByLabelText("图像模型")).not.toBeInTheDocument();
    fireEvent.change(screen.getByLabelText("文本模型"), { target: { value: "text-only" } });
    fireEvent.click(screen.getByRole("button", { name: "保存配置" }));
    await waitFor(() => expect(mocks.rpc).toHaveBeenCalledWith("provider.set", {
      baseUrl: config.baseUrl, model: "text-only", timeoutMs: 60000, maxRetries: 1, clearApiKey: false,
    }));
  });
  it("reports a failed sync notification after saving model settings", async () => {
    const implementation = mocks.rpc.getMockImplementation()!;
    mocks.rpc.mockImplementation((method, params) => method === "provider.set"
      ? Promise.resolve({ syncNotificationError: true }) : implementation(method, params));
    mount();
    await screen.findByDisplayValue(config.baseUrl);
    fireEvent.click(screen.getByRole("tab", { name: "模型服务" }));
    fireEvent.click(screen.getByRole("button", { name: "保存配置" }));
    expect(await screen.findByText("模型配置已保存，但未能通知配置管理器同步。")).toBeInTheDocument();
  });
  it("surfaces NEW_KEY_REQUIRED without submitting or displaying the old key", async () => {
    const implementation = mocks.rpc.getMockImplementation()!;
    mocks.rpc.mockImplementation((method, params) => method === "provider.set"
      ? Promise.reject(new Error("NEW_KEY_REQUIRED: supply a new key")) : implementation(method, params));
    mount();
    await screen.findByDisplayValue(config.baseUrl);
    fireEvent.click(screen.getByRole("tab", { name: "模型服务" }));
    fireEvent.change(screen.getByLabelText("服务地址（Base URL）"), { target: { value: "https://other.example/v1" } });
    fireEvent.click(screen.getByRole("button", { name: "保存配置" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("NEW_KEY_REQUIRED");
    const call = mocks.rpc.mock.calls.find(([method]) => method === "provider.set");
    expect(call?.[1]).not.toHaveProperty("apiKey");
  });
  it("preserves drafts and password while hiding inactive panels and supports keyboard tabs", async () => {
    mount();
    await screen.findByDisplayValue(config.baseUrl);
    const desktop = screen.getByRole("tab", { name: "桌面偏好" });
    expect(desktop).toHaveAttribute("aria-selected", "true");
    expect(screen.getAllByRole("tabpanel")).toHaveLength(1);
    const panels = screen.getAllByRole("tabpanel", { hidden: true });
    expect(panels).toHaveLength(4);
    expect(panels[1]).toHaveAttribute("hidden");
    expect(panels[1]).toHaveAttribute("inert");
    fireEvent.change(screen.getByLabelText("全局快捷键"), { target: { value: "Ctrl+Shift+K" } });
    fireEvent.keyDown(desktop, { key: "ArrowRight" });
    expect(screen.getByRole("tab", { name: "模型服务" })).toHaveFocus();
    fireEvent.change(screen.getByLabelText("文本模型"), { target: { value: "draft-model" } });
    fireEvent.change(screen.getByLabelText("API Key · 已保存，留空保留"), { target: { value: "test-only-secret" } });
    fireEvent.keyDown(screen.getByRole("tab", { name: "模型服务" }), { key: "End" });
    expect(screen.getByRole("tab", { name: "本地服务" })).toHaveFocus();
    fireEvent.keyDown(screen.getByRole("tab", { name: "本地服务" }), { key: "Home" });
    expect(screen.getByLabelText("全局快捷键")).toHaveValue("Ctrl+Shift+K");
    fireEvent.keyDown(desktop, { key: "ArrowLeft" });
    expect(screen.getByRole("tab", { name: "本地服务" })).toHaveFocus();
    fireEvent.click(screen.getByRole("tab", { name: "模型服务" }));
    expect(screen.getByLabelText("文本模型")).toHaveValue("draft-model");
    expect(screen.getByLabelText("API Key · 已保存，留空保留")).toHaveValue("test-only-secret");
    expect(mocks.rpc.mock.calls.some(([method]) => method.endsWith(".set"))).toBe(false);
  });
  it("tests the clicked draft immediately without a confirmation or save and blocks duplicates", async () => {
    let finish!: (value: object) => void;
    const implementation = mocks.rpc.getMockImplementation()!;
    mocks.rpc.mockImplementation((method, params) => method === "provider.test"
      ? new Promise((resolve) => { finish = resolve; }) : implementation(method, params));
    mount();
    await screen.findByDisplayValue(config.baseUrl);
    fireEvent.click(screen.getByRole("tab", { name: "模型服务" }));
    const address = screen.getByLabelText("服务地址（Base URL）");
    fireEvent.change(address, { target: { value: "https://draft.example/v1" } });
    fireEvent.change(screen.getByLabelText("文本模型"), { target: { value: "draft-model" } });
    fireEvent.change(screen.getByLabelText("API Key · 已保存，留空保留"), { target: { value: "test-only-secret" } });
    fireEvent.click(screen.getByRole("button", { name: "测试连接" }));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(screen.queryByRole("checkbox", { name: /用量费用/ })).not.toBeInTheDocument();
    fireEvent.change(address, { target: { value: "https://later.example/v1" } });
    expect(mocks.rpc).toHaveBeenCalledWith("provider.test", {
      baseUrl: "https://draft.example/v1", model: "draft-model", apiKey: "test-only-secret",
      clearApiKey: false, timeoutMs: 60000, maxRetries: 1, consent: true,
    });
    const testing = screen.getByRole("button", { name: "正在测试连接…" });
    expect(testing).toBeDisabled();
    fireEvent.click(testing);
    expect(mocks.rpc.mock.calls.filter(([method]) => method === "provider.test")).toHaveLength(1);
    expect(mocks.rpc.mock.calls.filter(([method]) => method === "provider.get")).toHaveLength(1);
    expect(mocks.rpc.mock.calls.some(([method]) => method.endsWith(".set"))).toBe(false);
    finish({ ok: true, model: "draft-model", elapsedMs: 12 });
    expect(await screen.findByRole("status")).toHaveTextContent("连接测试成功 · draft-model · 12 ms");
  });
  it("validates incomplete drafts and shows backend test errors without a key", async () => {
    const implementation = mocks.rpc.getMockImplementation()!;
    mocks.rpc.mockImplementation((method, params) => method === "provider.test"
      ? Promise.reject(new Error("NEW_KEY_REQUIRED")) : implementation(method, params));
    mount();
    await screen.findByDisplayValue(config.baseUrl);
    fireEvent.click(screen.getByRole("tab", { name: "模型服务" }));
    fireEvent.change(screen.getByLabelText("文本模型"), { target: { value: " " } });
    expect(screen.getByRole("button", { name: "测试连接" })).toBeDisabled();
    fireEvent.change(screen.getByLabelText("文本模型"), { target: { value: "new-model" } });
    fireEvent.change(screen.getByLabelText("服务地址（Base URL）"), { target: { value: "invalid" } });
    expect(screen.getByRole("button", { name: "测试连接" })).toBeDisabled();
    fireEvent.change(screen.getByLabelText("服务地址（Base URL）"), { target: { value: "https://new.example/v1" } });
    fireEvent.click(screen.getByLabelText("清除已保存的密钥"));
    fireEvent.click(screen.getByRole("button", { name: "测试连接" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("NEW_KEY_REQUIRED");
    const payload = mocks.rpc.mock.calls.find(([method]) => method === "provider.test")?.[1];
    expect(payload).not.toHaveProperty("apiKey");
    expect(payload).toHaveProperty("clearApiKey", true);
  });
});
describe("provider consent targets", () => {
  it("keeps saved-provider consumers reading saved configuration", async () => {
    render(<I18nProvider><ProviderConsent title="Saved consent" detail="Saved detail" onCancel={vi.fn()} onConfirm={vi.fn()} /></I18nProvider>);
    expect(await screen.findByText(config.baseUrl)).toBeInTheDocument();
    expect(mocks.rpc).toHaveBeenCalledWith("provider.get");
    expect(screen.getByRole("button", { name: "确认" })).toBeEnabled();
    expect(screen.queryByRole("checkbox")).not.toBeInTheDocument();
  });
  it("uses only explicit targets without a fee checkbox when the target changes", async () => {
    const cancel = vi.fn(), confirm = vi.fn();
    const view = (baseUrl: string) => <I18nProvider><ProviderConsent title="Draft consent" detail="Draft detail" target={{ baseUrl, model: "draft" }} onCancel={cancel} onConfirm={confirm} /></I18nProvider>;
    const { rerender } = render(view("https://one.example/v1"));
    await screen.findByText("https://one.example/v1");
    expect(screen.getByRole("button", { name: "确认" })).toBeEnabled();
    rerender(view("https://two.example/v1"));
    expect(await screen.findByText("https://two.example/v1")).toBeInTheDocument();
    expect(screen.queryByText("https://one.example/v1")).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "确认" })).toBeEnabled();
    expect(screen.queryByRole("checkbox")).not.toBeInTheDocument();
    expect(mocks.rpc).not.toHaveBeenCalledWith("provider.get");
  });
});

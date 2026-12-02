import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Titlebar } from "./Titlebar";

const native = vi.hoisted(() => ({
  invoke: vi.fn(),
  isMaximized: vi.fn(),
  onResized: vi.fn(),
  unlisten: vi.fn(),
}));
vi.mock("@tauri-apps/api/core", () => ({ invoke: native.invoke }));
vi.mock("@tauri-apps/api/window", () => ({ getCurrentWindow: () => native }));

beforeEach(() => {
  vi.clearAllMocks();
  vi.stubEnv("DEV", true);
  Object.defineProperty(window, "__TAURI_INTERNALS__", { value: {}, configurable: true });
  native.isMaximized.mockResolvedValue(false);
  native.onResized.mockResolvedValue(native.unlisten);
  native.invoke.mockResolvedValue({ requested: true });
});
afterEach(() => {
  vi.unstubAllEnvs();
  delete (window as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__;
});

const renderBar = (onError = vi.fn()) => render(<Titlebar onError={onError}><span>Workbench</span></Titlebar>);
const button = () => screen.getByRole("button", { name: "切换开发者工具" });

describe("development DevTools control", () => {
  it("shows an accessible, focusable toggle only in a desktop development build", () => {
    renderBar();
    expect(button()).toBeEnabled();
    expect(button()).toHaveAttribute("title", "切换开发者工具");
    expect(button()).toHaveClass("icon");
    expect(button()).not.toHaveAttribute("aria-pressed");
    button().focus();
    expect(button()).toHaveFocus();
    expect(native.invoke).not.toHaveBeenCalled();
  });

  it("hides DevTools in release even in the desktop runtime", () => {
    vi.stubEnv("DEV", false);
    renderBar();
    expect(screen.queryByRole("button", { name: "切换开发者工具" })).not.toBeInTheDocument();
    expect(native.invoke).not.toHaveBeenCalled();
  });

  it("hides DevTools in a development browser preview", () => {
    delete (window as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__;
    renderBar();
    expect(screen.queryByRole("button", { name: "切换开发者工具" })).not.toBeInTheDocument();
    expect(native.invoke).not.toHaveBeenCalled();
  });

  it("requests each toggle through RPC and blocks repeated clicks while busy", async () => {
    let resolve!: (value: unknown) => void;
    native.invoke.mockImplementationOnce(() => new Promise((done) => { resolve = done; }));
    const onError = vi.fn();
    renderBar(onError);
    fireEvent.click(button());
    expect(button()).toBeDisabled();
    fireEvent.click(button());
    expect(native.invoke).toHaveBeenCalledExactlyOnceWith("rpc", { method: "desktop.devtools.toggle", params: {} });
    await act(async () => resolve({ requested: true }));
    expect(button()).toBeEnabled();
    expect(button()).not.toHaveAttribute("aria-pressed");
    fireEvent.click(button());
    await waitFor(() => expect(native.invoke).toHaveBeenCalledTimes(2));
    await waitFor(() => expect(button()).toBeEnabled());
    expect(onError).not.toHaveBeenCalled();
  });

  it("reports native failures and allows a retry without claiming an open state", async () => {
    native.invoke.mockRejectedValueOnce("WebView2 could not open DevTools");
    const onError = vi.fn();
    renderBar(onError);
    fireEvent.click(button());
    await waitFor(() => expect(onError).toHaveBeenCalledExactlyOnceWith("WebView2 could not open DevTools"));
    expect(button()).toBeEnabled();
    expect(button()).toHaveAttribute("aria-label", "切换开发者工具");
    expect(button()).not.toHaveAttribute("aria-pressed");
    fireEvent.click(button());
    await waitFor(() => expect(native.invoke).toHaveBeenCalledTimes(2));
    await waitFor(() => expect(button()).toBeEnabled());
    expect(onError).toHaveBeenCalledOnce();
  });
});

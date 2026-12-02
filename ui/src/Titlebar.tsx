import { useEffect, useRef, useState, type ReactNode } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Minus, Square, Copy, TerminalSquare, X } from "lucide-react";
import { errorText, isDesktop, rpc } from "./api";
import { useI18n } from "./i18n";

export function Titlebar({ children, onError }: { children: ReactNode; onError: (error: string) => void }) {
  const { t, preferences } = useI18n();
  const [maximized, setMaximized] = useState(false);
  const [devtoolsBusy, setDevtoolsBusy] = useState(false);
  const devtoolsPending = useRef(false);
  useEffect(() => {
    if (!isDesktop()) return;
    let disposed = false;
    let unlisten: (() => void) | undefined;
    const win = getCurrentWindow();
    const refresh = () => { void win.isMaximized().then((value) => { if (!disposed) setMaximized(value); }).catch(() => {}); };
    refresh();
    win.onResized(refresh).then((fn) => { if (disposed) fn(); else unlisten = fn; }).catch(() => {});
    return () => { disposed = true; unlisten?.(); };
  }, []);
  async function action(kind: "minimize" | "toggleMaximize" | "close" | "startDragging") {
    if (!isDesktop()) return;
    try {
      const win = getCurrentWindow();
      // Native close applies the tray preference and the unsaved-edits guard.
      await win[kind]();
      if (kind === "toggleMaximize") setMaximized(await win.isMaximized());
    } catch (e) { onError(errorText(e)); }
  }
  async function toggleDevtools() {
    if (!import.meta.env.DEV || !isDesktop() || devtoolsPending.current) return;
    devtoolsPending.current = true;
    setDevtoolsBusy(true);
    try {
      await rpc("desktop.devtools.toggle");
    } catch (e) { onError(errorText(e)); }
    finally {
      devtoolsPending.current = false;
      setDevtoolsBusy(false);
    }
  }
  return (
    <div className="topbar"
      onMouseDown={(e) => { if (e.target === e.currentTarget && e.button === 0 && e.detail === 1) void action("startDragging"); }}
      onDoubleClick={(e) => { if (e.target === e.currentTarget) void action("toggleMaximize"); }}>
      {children}
      <div className="titlebar-end">
        <div className="topbar-right"><span className="status-dot" />LOCAL WORKSPACE</div>
        <div className="window-controls">
          {import.meta.env.DEV && isDesktop() && <button className="icon" disabled={devtoolsBusy} aria-label={t("切换开发者工具")} title={t("切换开发者工具")} onClick={() => void toggleDevtools()}><TerminalSquare size={15} /></button>}
          <button className="icon" disabled={!isDesktop()} aria-label={t("最小化")} title={t("最小化")} onClick={() => void action("minimize")}><Minus size={15} /></button>
          <button className="icon" disabled={!isDesktop()} aria-label={t(maximized ? "还原窗口" : "最大化")} title={t(maximized ? "还原窗口" : "最大化")} onClick={() => void action("toggleMaximize")}>{maximized ? <Copy size={13} /> : <Square size={13} />}</button>
          <button className="icon window-close" disabled={!isDesktop()} aria-label={t(preferences.closeToTray === false ? "关闭" : "关闭到托盘")} title={t(preferences.closeToTray === false ? "关闭" : "关闭到托盘")} onClick={() => void action("close")}><X size={16} /></button>
        </div>
      </div>
    </div>
  );
}

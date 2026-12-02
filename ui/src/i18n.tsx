import { createContext, useContext, useEffect, useState, type ReactNode } from "react";
import { listen } from "@tauri-apps/api/event";
import { isDesktop, rpc } from "./api";
import { translator, type Locale } from "./messages";
export { translator, type Locale, type MessageKey } from "./messages";

export interface Preferences {
  locale: Locale;
  globalShortcut: string;
  autoStart: boolean;
  silentStart: boolean;
  closeToTray?: boolean;
  timeoutMs?: number;
  maxRetries?: number;
  imageModel?: string;
  shortcutError?: string | null;
  autoStartError?: string | null;
  trayError?: string | null;
  presentationError?: string | null;
  effectiveShortcut?: string | null;
  effectiveShortcuts?: string[];
  autoStartEnabled?: boolean | null;
  trayAvailable?: boolean;
}
export const defaultPreferences: Preferences = { locale: "zh-CN", globalShortcut: "Alt+Shift+P", autoStart: false, silentStart: false, closeToTray: true };
const Context = createContext({ locale: "zh-CN" as Locale, t: translator("zh-CN"), preferences: defaultPreferences, updatePreferences: (_p: Partial<Preferences>) => {} });
export function I18nProvider({ children }: { children: ReactNode }) {
  const [preferences, setPreferences] = useState(defaultPreferences);
  const updatePreferences = (p: Partial<Preferences>) => setPreferences((old) => ({ ...old, ...p, locale: p.locale === "en" ? "en" : p.locale === "zh-CN" ? "zh-CN" : old.locale }));
  useEffect(() => {
    if (!isDesktop()) return;
    let disposed = false;
    let unlisten: (() => void) | undefined;
    let receivedEvent = false;
    listen<Preferences>("preferences-changed", ({ payload }) => {
      receivedEvent = true;
      if (!disposed) updatePreferences(payload);
    }).then((fn) => { if (disposed) fn(); else unlisten = fn; }).catch(() => {});
    // settings.get provides the persisted locale; desktop.get adds runtime status.
    void rpc<Preferences>("settings.get").then((p) => { if (!disposed && !receivedEvent && p) updatePreferences(p); }).catch(() => {});
    return () => { disposed = true; unlisten?.(); };
  }, []);
  useEffect(() => {
    document.documentElement.lang = preferences.locale;
    document.title = translator(preferences.locale)("应用标题");
  }, [preferences.locale]);
  return <Context.Provider value={{ locale: preferences.locale, t: translator(preferences.locale), preferences, updatePreferences }}>{children}</Context.Provider>;
}
export const useI18n = () => useContext(Context);

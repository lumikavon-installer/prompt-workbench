import { useEffect, useId, useRef, useState } from "react";
import "./settings-tabs.css";
import { ConfigSync } from "./ConfigSync";
import { open, save } from "@tauri-apps/plugin-dialog";
import { Download, Upload, ShieldCheck } from "lucide-react";
import { rpc, errorText, isDesktop } from "./api";
import { SystemPanel } from "./SystemPanel";
import { Confirm, Field } from "./components";
import { useI18n, type Preferences, type Locale } from "./i18n";
interface Config {
  baseUrl: string;
  model: string;
  timeoutMs: number;
  maxRetries: number;
  configured: boolean;
  hasApiKey: boolean;
}
export function SettingsPanel({ onImported }: { onImported: () => void }) {
  const { locale, t, preferences, updatePreferences } = useI18n();
  const [desktopDraft, setDesktopDraft] = useState({
    globalShortcut: preferences.globalShortcut ?? "Alt+Shift+P",
    autoStart: preferences.autoStart ?? false,
    silentStart: preferences.silentStart ?? false,
    closeToTray: preferences.closeToTray ?? true,
  });
  const [config, setConfig] = useState<Config>({
    baseUrl: "https://api.openai.com/v1", model: "",
    timeoutMs: 60000, maxRetries: 1, configured: false, hasApiKey: false,
  });
  const [desktopLoaded, setDesktopLoaded] = useState(false);
  const savedDesktop = useRef(desktopDraft);
  const savedConfig = useRef<Config | null>(null);
  const [apiKey, setApiKey] = useState("");
  const [clearKey, setClearKey] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [message, setMessage] = useState("");
  const [tab, setTab] = useState(0);
  const tabId = useId();
  const tabs = ["桌面偏好", "模型服务", "备份与迁移", "本地服务"] as const;
  const [testing, setTesting] = useState(false);
  const testLock = useRef(false);
  let validDraft = false;
  try {
    const url = new URL(config.baseUrl);
    validDraft = ["http:", "https:"].includes(url.protocol) && !!config.model.trim() && Number.isInteger(config.timeoutMs) && config.timeoutMs >= 1000 && config.timeoutMs <= 180000 && Number.isInteger(config.maxRetries) && config.maxRetries >= 0 && config.maxRetries <= 2;
  } catch { /* An incomplete URL cannot be tested. */ }
  const [backup, setBackup] = useState<string | null>(null);
  const [filename, setFilename] = useState("");
  useEffect(() => {
    if (!isDesktop()) return;
    let disposed = false;
    void rpc<Config>("provider.get").then((p) => { if (!disposed) { savedConfig.current = p; setConfig(p); } }).catch((e) => { if (!disposed) setError(errorText(e)); });
    void rpc<Preferences>("desktop.get").then((p) => {
      if (disposed) return;
      updatePreferences(p);
      const next = { globalShortcut: p.globalShortcut ?? "Alt+Shift+P", autoStart: p.autoStart ?? false, silentStart: p.silentStart ?? false, closeToTray: p.closeToTray ?? true };
      savedDesktop.current = next;
      setDesktopDraft(next);
      setDesktopLoaded(true);
    }).catch((e) => { if (!disposed) setError(errorText(e)); });
    return () => { disposed = true; };
  }, []);
  useEffect(() => {
    if (!desktopLoaded) return;
    const next = { globalShortcut: preferences.globalShortcut, autoStart: preferences.autoStart, silentStart: preferences.silentStart, closeToTray: preferences.closeToTray ?? true };
    const previous = savedDesktop.current;
    setDesktopDraft(old => {
      const merged = { ...next };
      for (const key of Object.keys(old) as (keyof typeof old)[]) if (old[key] !== previous[key]) Object.assign(merged, { [key]: old[key] });
      return merged;
    });
    savedDesktop.current = next;
    const baseline = savedConfig.current;
    if (baseline && preferences.timeoutMs !== undefined && preferences.maxRetries !== undefined) {
      const timeoutMs = preferences.timeoutMs, maxRetries = preferences.maxRetries;
      setConfig(old => ({ ...old, timeoutMs: old.timeoutMs === baseline.timeoutMs ? timeoutMs : old.timeoutMs, maxRetries: old.maxRetries === baseline.maxRetries ? maxRetries : old.maxRetries }));
      savedConfig.current = { ...baseline, timeoutMs, maxRetries };
    }
  }, [preferences, desktopLoaded]);
  async function action(fn: () => Promise<void>) {
    setBusy(true);
    setError("");
    setMessage("");
    try { await fn(); } catch (e) { setError(errorText(e)); } finally { setBusy(false); }
  }
  return (
    <div className="settings-content">
      {error && <div className="error" role="alert">{error}</div>}
      {message && <div className="success" role="status">{message}</div>}
      <div className="settings-tabs" role="tablist" aria-label={t("设置分组")}>
        {tabs.map((label, index) => <button key={label} type="button" role="tab"
          id={`${tabId}-tab-${index}`} aria-controls={`${tabId}-panel-${index}`}
          aria-selected={tab === index} tabIndex={tab === index ? 0 : -1}
          onClick={() => setTab(index)} onKeyDown={(event) => {
            let next = index;
            if (event.key === "ArrowRight") next = (index + 1) % tabs.length;
            else if (event.key === "ArrowLeft") next = (index + tabs.length - 1) % tabs.length;
            else if (event.key === "Home") next = 0;
            else if (event.key === "End") next = tabs.length - 1;
            else return;
            event.preventDefault();
            setTab(next);
            document.getElementById(`${tabId}-tab-${next}`)?.focus();
          }}>{t(label)}</button>)}
      </div>
      <section className="settings-tab-panel" role="tabpanel" id={`${tabId}-panel-0`} aria-labelledby={`${tabId}-tab-0`} hidden={tab !== 0} inert={tab !== 0} tabIndex={0}>
      <div className="panel-intro"><h3>{t("桌面偏好")}</h3></div>
      {isDesktop() && <ConfigSync />}
      {!isDesktop() && <p className="info">{t("此功能仅在桌面应用中可用。")}</p>}
      <form onSubmit={(e) => {
        e.preventDefault();
        if (!desktopLoaded) return;
        void action(async () => {
          const result = await rpc<Preferences>("desktop.set", {
            globalShortcut: desktopDraft.globalShortcut,
            autoStart: desktopDraft.autoStart,
            silentStart: desktopDraft.silentStart,
            closeToTray: desktopDraft.closeToTray,
          });
          updatePreferences(result);
          setDesktopDraft({ globalShortcut: result.globalShortcut, autoStart: result.autoStart, silentStart: result.silentStart, closeToTray: result.closeToTray ?? true });
          setMessage(t("桌面偏好已保存"));
        });
      }}>
        <fieldset disabled={busy || !isDesktop() || !desktopLoaded} style={{ border: 0, padding: 0, margin: 0, minWidth: 0 }}>
        <div className="desktop-startup-options">
          <label className="checkbox"><input type="checkbox" checked={desktopDraft.autoStart} onChange={(e) => setDesktopDraft({ ...desktopDraft, autoStart: e.target.checked })} />{t("开机启动")}</label>
          <label className="checkbox"><input type="checkbox" checked={desktopDraft.silentStart} onChange={(e) => setDesktopDraft({ ...desktopDraft, silentStart: e.target.checked })} />{t("静默启动")}</label>
          <label className="checkbox"><input type="checkbox" checked={desktopDraft.closeToTray} onChange={(e) => setDesktopDraft({ ...desktopDraft, closeToTray: e.target.checked })} />{t("关闭到托盘")}</label>
        </div>
        <p className="muted">{t("静默启动时不显示主窗口，可通过托盘或全局快捷键唤出。")}</p>
        <p className="muted">{t("关闭到托盘开启时隐藏窗口；关闭后退出应用，未保存的修改会先确认。")}</p>
        <Field label={t("界面语言")}>
          <select value={locale} onChange={(e) => {
            const nextLocale = e.target.value as Locale;
            void action(async () => {
              const result = await rpc<Preferences>("desktop.set", { locale: nextLocale });
              updatePreferences(result);
            });
          }}>
            <option value="zh-CN">简体中文</option><option value="en">English</option>
          </select>
        </Field>
        <Field label={t("全局快捷键")}>
          <input value={desktopDraft.globalShortcut} disabled={busy || !isDesktop()} onChange={(e) => setDesktopDraft({ ...desktopDraft, globalShortcut: e.target.value })} />
        </Field>
        <p className="muted">{t("快捷键格式示例：Alt+Shift+P。系统占用或冲突时会显示错误。")}</p>
        <button type="button" disabled={busy || !isDesktop()} onClick={() => setDesktopDraft({ ...desktopDraft, globalShortcut: "Alt+Shift+P" })}>{t("恢复默认快捷键")}</button>
        <button className="primary" disabled={busy || !isDesktop() || !desktopLoaded}>{t("保存桌面偏好")}</button>
        </fieldset>
      </form>
      {(preferences.effectiveShortcuts !== undefined || preferences.effectiveShortcut !== undefined) && <p className="info">{t("全局快捷键")}: {(preferences.effectiveShortcuts ?? (preferences.effectiveShortcut ? [preferences.effectiveShortcut] : [])).join(", ") || "—"}</p>}
      {preferences.autoStartEnabled !== undefined && <p className="info">{t("开机启动")}: {preferences.autoStartEnabled === null ? "—" : t(preferences.autoStartEnabled ? "运行中" : "已停止")}</p>}
      {preferences.trayAvailable === false && <p className="error" role="alert">{t("托盘不可用，请检查桌面环境。")}</p>}
      {[preferences.shortcutError, preferences.autoStartError, preferences.trayError, preferences.presentationError].map((diagnostic, index) => diagnostic ? <p className="error" role="alert" key={index}>{diagnostic}</p> : null)}
      </section>
      <section className="settings-tab-panel" role="tabpanel" id={`${tabId}-panel-1`} aria-labelledby={`${tabId}-tab-1`} hidden={tab !== 1} inert={tab !== 1} tabIndex={0}>
      <div className="panel-intro">
        <h3>{t("模型服务")}</h3>
        <p>{t("连接兼容 OpenAI 协议的服务，供正文优化和连接测试使用。")}</p>
      </div>
      <form onSubmit={(e) => {
        e.preventDefault();
        void action(async () => {
          const result = await rpc<{ syncNotificationError?: boolean }>("provider.set", {
            baseUrl: config.baseUrl, model: config.model,
            timeoutMs: config.timeoutMs, maxRetries: config.maxRetries,
            ...(apiKey ? { apiKey } : {}), clearApiKey: clearKey,
          });
          setApiKey("");
          setClearKey(false);
          const saved = await rpc<Config>("provider.get");
          savedConfig.current = saved;
          setConfig(saved);
          setMessage(t(result?.syncNotificationError ? "模型配置已保存，但未能通知配置管理器同步。" : "模型配置已保存"));
        });
      }}>
        <fieldset disabled={busy} style={{ border: 0, padding: 0, margin: 0, minWidth: 0 }}>
        <Field label={t("服务地址（Base URL）")}>
          <input type="url" required value={config.baseUrl} onChange={(e) => setConfig({ ...config, baseUrl: e.target.value })} placeholder="https://api.openai.com/v1" />
        </Field>
        <Field label={t("文本模型")}><input value={config.model} onChange={(e) => setConfig({ ...config, model: e.target.value })} placeholder={t("输入服务商支持的模型 ID")} /></Field>
        <Field label={t("API Key · {status}", { status: t(config.hasApiKey ? "已保存，留空保留" : "尚未配置") })}>
          <input type="password" autoComplete="off" value={apiKey} onChange={(e) => { setApiKey(e.target.value); if (e.target.value) setClearKey(false); }} placeholder={t("保存在本地 YAML 文件中")} />
        </Field>
        <p className="info"><ShieldCheck size={16} />{t("本应用保存的密钥以明文存入本地 YAML；管理器加密的密钥需要管理器运行才能使用。")}</p>
        <p className="info">{t("配置文件")}: <code>~/.config/ai.yml</code></p>
        <label className="checkbox"><input type="checkbox" checked={clearKey} onChange={(e) => { setClearKey(e.target.checked); if (e.target.checked) setApiKey(""); }} />{t("清除已保存的密钥")}</label>
        <div className="metadata-grid">
          <Field label={t("超时（毫秒）")}><input type="number" min={1000} max={180000} value={config.timeoutMs} onChange={(e) => setConfig({ ...config, timeoutMs: Number(e.target.value) })} /></Field>
          <Field label={t("失败重试次数")}><input type="number" min={0} max={2} value={config.maxRetries} onChange={(e) => setConfig({ ...config, maxRetries: Number(e.target.value) })} /></Field>
        </div>
        <div className="button-row">
          <button className="primary" disabled={busy || !isDesktop()}>{t("保存配置")}</button>
          <button type="button" disabled={busy || testing || !isDesktop() || !validDraft} onClick={() => {
            if (testLock.current) return;
            testLock.current = true;
            setTesting(true);
            setError("");
            setMessage("");
            const snapshot = { baseUrl: config.baseUrl, model: config.model,
              ...(apiKey.trim() ? { apiKey } : {}), clearApiKey: clearKey,
              timeoutMs: config.timeoutMs, maxRetries: config.maxRetries };
            void rpc<{ ok: true; model: string; elapsedMs: number }>("provider.test", { ...snapshot, consent: true })
              .then((result) => setMessage(t("连接测试成功 · {model} · {elapsed} ms", { model: result.model, elapsed: result.elapsedMs })))
              .catch((e) => setError(errorText(e)))
              .finally(() => { testLock.current = false; setTesting(false); });
          }}>{t(testing ? "正在测试连接…" : "测试连接")}</button>
        </div>
        </fieldset>
      </form>
      <p className="muted">{t("测试只使用当前表单，不会保存配置。")}</p>
      </section>
      <section className="settings-tab-panel" role="tabpanel" id={`${tabId}-panel-2`} aria-labelledby={`${tabId}-tab-2`} hidden={tab !== 2} inert={tab !== 2} tabIndex={0}>
      <h3>{t("备份与迁移")}</h3>
      <p className="muted">{t("导出本地提示词及历史数据。模型密钥不包含在备份中；导入前请先备份现有数据。")}</p>
      <div className="button-row">
        <button disabled={busy || !isDesktop()} onClick={() => void action(async () => {
          const path = await save({ title: t("导出提示词备份"), defaultPath: `prompt-workbench-${new Date().toISOString().slice(0, 10)}.json`, filters: [{ name: t("JSON 备份"), extensions: ["json"] }] });
          if (!path) return;
          await rpc("backup.export_file", { path });
          setMessage(t("备份已保存到：{path}", { path }));
        })}><Download size={16} />{t("导出 JSON 备份")}</button>
        <button disabled={busy || !isDesktop()} onClick={() => void action(async () => {
          const path = await open({ title: t("选择提示词备份"), multiple: false, directory: false, filters: [{ name: t("JSON 备份"), extensions: ["json"] }] });
          if (typeof path === "string") { setBackup(path); setFilename(path.split(/[\\/]/).pop() || path); }
        })}><Upload size={16} />{t("导入 JSON 备份")}</button>
      </div>
      </section>
      <section className="settings-tab-panel" role="tabpanel" id={`${tabId}-panel-3`} aria-labelledby={`${tabId}-tab-3`} hidden={tab !== 3} inert={tab !== 3} tabIndex={0}>
        <SystemPanel />
      </section>
      {backup && <Confirm title={t("导入 {filename}？", { filename })} detail={t("导入会合并备份内容，遇到重复 ID 时创建副本，不覆盖现有提示词。请确保备份来源可信。")}
        onCancel={() => setBackup(null)} onConfirm={() => {
          const path = backup;
          setBackup(null);
          void action(async () => {
            const result = await rpc<{ imported?: number }>("backup.import_file", { path });
            setMessage(t("备份导入完成") + (result?.imported !== undefined ? t("，导入 {count} 条记录", { count: result.imported }) : ""));
            onImported();
          });
        }} />}
    </div>
  );
}

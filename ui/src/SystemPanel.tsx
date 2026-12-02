import { useEffect, useRef, useState } from "react";
import { rpc, errorText, isDesktop } from "./api";
import { useI18n } from "./i18n";
export function SystemPanel() {
  const { t } = useI18n();
  const [info, setInfo] = useState<any>(null),
    [status, setStatus] = useState<any>(null),
    [error, setError] = useState(""),
    [busy, setBusy] = useState(false);
  const locked = useRef(false);
  const sequence = useRef(0);
  const controls = useRef<HTMLDivElement>(null);
  const restoreFocus = useRef<HTMLElement | null>(null);
  useEffect(() => {
    if (!busy && restoreFocus.current) {
      if (document.activeElement === document.body && restoreFocus.current.isConnected) restoreFocus.current.focus();
      restoreFocus.current = null;
    }
  }, [busy]);
  async function load(method?: "socket.start" | "socket.stop") {
    if (!isDesktop() || locked.current) return;
    locked.current = true;
    const current = ++sequence.current;
    const active = document.activeElement;
    if (active instanceof HTMLElement && controls.current?.contains(active)) restoreFocus.current = active;
    setBusy(true);
    setError("");
    try {
      if (method) {
        const result = await rpc<{ running: boolean }>(method);
        if (current !== sequence.current) return;
        setStatus((previous: any) => ({ ...previous, ...result }));
      }
      const [i, s] = await Promise.allSettled([rpc("system.info"), rpc("socket.status")]);
      if (current !== sequence.current) return;
      if (i.status === "fulfilled") setInfo(i.value);
      if (s.status === "fulfilled") setStatus(s.value);
      else setStatus(null);
      setError([i, s].filter((result) => result.status === "rejected")
        .map((result) => errorText((result as PromiseRejectedResult).reason)).join(" · "));
    } catch (e) {
      if (current === sequence.current) {
        setStatus(null);
        setError(errorText(e));
      }
    } finally {
      if (current === sequence.current) {
        locked.current = false;
        setBusy(false);
      }
    }
  }
  useEffect(() => {
    void load();
    return () => { sequence.current++; locked.current = false; };
  }, []);
  return (
    <>
      <div className="settings-divider" />
      <h3>{t("本地服务与存储")}</h3>
      <p className="muted">
        {t("桌面应用通过本地 Socket 为命令行和工具提供同一份提示词数据。")}
      </p>
      {error && <p className="error" role="alert">{error}</p>}
      {info && (
        <dl className="system-info">
          <dt>{t("版本")}</dt><dd>{info.version}</dd>
          <dt>{t("数据目录")}</dt><dd>{info.dataDirectory}</dd>
          <dt>{t("Socket 路径")}</dt><dd>{status?.path || info.socket}</dd>
          <dt>{t("连接状态")}</dt>
          <dd>{status ? t(status.running ? "运行中" : "已停止") : "—"}
            {status?.error && ` · ${errorText(status.error)}`}
          </dd>
        </dl>
      )}
      <div ref={controls} className="button-row">
        <button disabled={busy || !status} onClick={() => void load(status.running ? "socket.stop" : "socket.start")}>
          {t(status?.running ? "停止本地服务" : "启动本地服务")}
        </button>
        <button disabled={busy || !isDesktop()} onClick={() => void load()}>{t("刷新状态")}</button>
      </div>
    </>
  );
}

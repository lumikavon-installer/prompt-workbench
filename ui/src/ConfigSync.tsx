import { useEffect, useRef, useState } from "react";
import { rpc } from "./api";
type Status = { registered?: boolean; enabled?: boolean; auto_sync?: boolean; manager_auto_sync?: boolean; running?: boolean; error_code?: string | null; last_synced_at?: string | null };
export function ConfigSync() {
  const [status, setStatus] = useState<Status>({});
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const lock = useRef(false);
  const alive = useRef(true);
  async function run(action: string, enabled?: boolean) {
    if (lock.current) return;
    lock.current = true; setBusy(true); setError("");
    try { const result = await rpc<Status>("desktop.config_sync", { action, enabled }); if (!result || typeof result !== "object") throw "SYNC_CONFIG"; if (alive.current) setStatus(result); }
    catch (e) { if (alive.current) setError(typeof e === "string" ? e : (e as { code?: string })?.code ?? "SYNC_CONFIG"); }
    finally { lock.current = false; if (alive.current) setBusy(false); }
  }
  useEffect(() => { alive.current = true; void run("status"); const timer = setInterval(() => void run("status"), 30000); return () => { alive.current = false; clearInterval(timer); }; }, []);
  return <section aria-label="AI Config Manager" style={{ border: "1px solid currentColor", padding: 12, marginBlock: 12, borderRadius: 8 }}>
    <h3>AI Config Manager</h3><p>Portable preferences · 跨设备偏好同步</p>
    <p role="status">{status.registered ? "Registered / 已注册" : "Waiting for manager / 等待管理器"} · {status.registered && !status.error_code ? "Connected / 已连接" : "Unavailable / 暂不可用"}</p>
    <fieldset disabled={busy || status.running} style={{ border: 0, padding: 0 }}>
      <label><input type="checkbox" checked={!!status.enabled} onChange={e => void run("enable", e.target.checked)} /> Enable sync / 启用同步</label>{" "}
      <label><input type="checkbox" checked={!!status.auto_sync} onChange={e => void run("auto", e.target.checked)} /> Automatic / 自动同步</label>{" "}
      <button type="button" disabled={!status.enabled} onClick={() => void run("run")}>Sync now / 立即同步</button>{" "}
      <button type="button" onClick={() => void run("status")}>Refresh / 刷新</button>
    </fieldset>
    <p>Manager schedule / 管理器自动计划: {status.manager_auto_sync ? "On / 开" : "Off / 关"}</p>
    <p>Last sync / 上次同步: {status.last_synced_at ?? "—"}</p>
    {(error || status.error_code) && <p role="alert">{error || status.error_code}</p>}
  </section>;
}

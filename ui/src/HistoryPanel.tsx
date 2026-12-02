import { useEffect, useState, useRef } from "react";
import { rpc, errorText } from "./api";
import { PromptBodyEditor } from "./PromptBodyEditor";
import { Confirm, formatDate } from "./components";
import { SafeImages } from "./SafeImages";
import type { Prompt } from "./types";
import { useI18n } from "./i18n";
export function HistoryPanel({
  prompt,
  dirty,
  onRestore,
  onError,
}: {
  prompt: Prompt;
  dirty: boolean;
  onRestore: (p: Prompt) => void;
  onError: (s: string) => void;
}) {
  const { t, locale } = useI18n();
  const [versions, setVersions] = useState<any[]>([]),
    [runs, setRuns] = useState<any[]>([]),
    [versionOffset, setVersionOffset] = useState(0),
    [runOffset, setRunOffset] = useState(0),
    [versionTotal, setVersionTotal] = useState(0),
    [runTotal, setRunTotal] = useState(0),
    [detailBusy, setDetailBusy] = useState(false),
    [selected, setSelected] = useState<any>(null),
    [run, setRun] = useState<any>(null),
    [restore, setRestore] = useState(false),
    [error, setError] = useState(""),
    [busy, setBusy] = useState(true);
  const sequence = useRef(0),
    detailSequence = useRef(0);
  const [versionFailed, setVersionFailed] = useState(false);
  const [runFailed, setRunFailed] = useState(false);
  const failedDetail = useRef<{ type: "version" | "run"; id: string } | null>(null);
  async function load() {
    const current = ++sequence.current;
    failedDetail.current = null;
    setVersionFailed(false);
    setRunFailed(false);
    setBusy(true);
    setError("");
    try {
      const [v, r] = await Promise.allSettled([
        rpc<{ items: any[]; total: number }>("versions.list", {
          id: prompt.id,
          limit: 50,
          offset: versionOffset,
        }),
        rpc<{ items: any[]; total: number }>("debug.list", {
          id: prompt.id,
          limit: 50,
          offset: runOffset,
        }),
      ]);
      if (current !== sequence.current) return;
      const errors: string[] = [];
      if (v.status === "fulfilled") {
        setVersions(v.value.items);
        setVersionTotal(v.value.total ?? v.value.items.length);
      } else {
        setVersions([]);
        setVersionTotal(0);
        setVersionFailed(true);
        errors.push(errorText(v.reason));
      }
      if (r.status === "fulfilled") {
        setRuns(r.value.items);
        setRunTotal(r.value.total ?? r.value.items.length);
      } else {
        setRuns([]);
        setRunTotal(0);
        setRunFailed(true);
        errors.push(errorText(r.reason));
      }
      setError(errors.join(" · "));
    } catch (e) {
      if (current === sequence.current) setError(errorText(e));
    } finally {
      if (current === sequence.current) setBusy(false);
    }
  }
  useEffect(() => {
    detailSequence.current++;
    setDetailBusy(false);
    void load();
    return () => {
      sequence.current++;
      detailSequence.current++;
    };
  }, [prompt.id, prompt.revision, versionOffset, runOffset]);
  async function selectDetail(type: "version" | "run", id: string) {
    const current = ++detailSequence.current;
    failedDetail.current = null;
    setDetailBusy(true);
    setError("");
    try {
      const detail = await rpc(
        type === "version" ? "versions.get" : "debug.get",
        type === "version" ? { id: prompt.id, version_id: id } : { id },
      );
      if (current === detailSequence.current) {
        if (type === "version") setSelected(detail);
        else setRun(detail);
      }
    } catch (e) {
      if (current === detailSequence.current) {
        failedDetail.current = { type, id };
        setError(errorText(e));
      }
    } finally {
      if (current === detailSequence.current) setDetailBusy(false);
    }
  }
  return (
    <>
      <div className="panel-intro">
        <h3>{t("每一步改进，都有迹可循")}</h3>
        <p>{t("恢复历史版本会新增版本，保留现有历史。")}</p>
      </div>
      {error && (
        <p role="alert" className="error">
          {error}
          <button disabled={busy || detailBusy} onClick={() => {
            const detail = failedDetail.current;
            if (detail) void selectDetail(detail.type, detail.id);
            else void load();
          }}>{t("重试")}</button>
        </p>
      )}
      {busy ? (
        <p role="status">{t("正在读取历史…")}</p>
      ) : (
        <>
          <h4>{t("版本历史")} · {versionFailed ? "—" : versionTotal}</h4>
          {!versionFailed && !versions.length && <p className="muted">{t("暂无版本记录")}</p>}
          {versions.map((v) => (
            <button
              className={`history-row ${selected?.id === v.id ? "active" : ""}`}
              key={v.id}
              onClick={() => void selectDetail("version", v.id)}
            >
              <strong>{t("版本")} {v.revision}</strong>
              <span>{formatDate(v.created_at, locale)}</span>
              <span>{t("查看差异 →")}</span>
            </button>
          ))}
          <HistoryPager
            name={t("版本")}
            offset={versionOffset}
            total={versionFailed ? 0 : versionTotal}
            onPage={(offset) => {
              setSelected(null);
              setVersionOffset(offset);
            }}
          />
          {detailBusy && <p role="status">{t("正在读取记录详情…")}</p>}
          {selected && (
            <>
              <div className="diff">
                <div>
                  <h4>{t("历史版本")} {selected.revision}</h4>
                  <PromptBodyEditor
                    label={`${t("历史版本")} ${selected.revision}`}
                    value={typeof selected.snapshot?.body === "string" ? selected.snapshot.body : typeof selected.body === "string" ? selected.body : t("版本正文格式无效")}
                    readOnly
                  />
                </div>
                <div>
                  <h4>{t("当前版本")} {prompt.revision}</h4>
                  <PromptBodyEditor label={t("当前版本")} value={prompt.body} readOnly />
                </div>
              </div>
              <button
                disabled={dirty || selected.revision === prompt.revision}
                onClick={() => setRestore(true)}
              >
                {t("恢复此版本")}
              </button>
              {dirty && <p className="muted">{t("请先保存当前修改再恢复版本。")}</p>}
            </>
          )}
          <h4 className="section-heading">{t("调试记录")} · {runFailed ? "—" : runTotal}</h4>
          {!runFailed && !runs.length && (
            <p className="muted">
              {t("暂无调试记录")}
            </p>
          )}
          {runs.map((r) => (
            <button
              className="history-row"
              key={r.id}
              onClick={() => void selectDetail("run", r.id)}
            >
              <strong>
                {t(r.mode === "provider" ? "模型调试" : "本地预览")}
                {r.error ? t(" · 失败") : ""}
              </strong>
              <span>{formatDate(r.created_at, locale)}</span>
              <span>{t("查看 →")}</span>
            </button>
          ))}
          <HistoryPager
            name={t("调试")}
            offset={runOffset}
            total={runFailed ? 0 : runTotal}
            onPage={(offset) => {
              setRun(null);
              setRunOffset(offset);
            }}
          />
          {run && (
            <div className="output">
              <h4>
                {t(run.mode === "provider" ? "模型调试记录" : "本地调试记录")} ·
                {t("版本")}{" "}
                {typeof run.prompt_revision === "number"
                  ? run.prompt_revision
                  : "—"}{" "}
                ·{" "}
                {run.elapsed_ms !== undefined
                  ? `${run.elapsed_ms} ms`
                  : t("本地预览")}
              </h4>
              {typeof run.rendered === "string" ? (
                <PromptBodyEditor label={t("记录正文")} value={run.rendered} readOnly />
              ) : <p className="muted">{t("记录正文格式无效")}</p>}
              {run.parameters && (
                <details>
                  <summary>{t("查看调用参数与变量")}</summary>
                  <pre>{JSON.stringify(run.parameters, null, 2)}</pre>
                </details>
              )}
              {run.error && (
                <p role="alert" className="error">
                  {errorText(run.error)}
                </p>
              )}
              {typeof run.result?.text === "string" && (
                <>
                  <h4>
                    {t("模型输出")} ·{" "}
                    {typeof run.result.model === "string"
                      ? run.result.model
                      : ""}
                  </h4>
                  <pre>{run.result.text}</pre>
                </>
              )}
              <SafeImages images={run.result?.images} />
            </div>
          )}
        </>
      )}
      {restore && (
        <Confirm
          title={t("恢复版本 {revision}？", { revision: selected.revision })}
          detail={t("将以此历史内容创建一个新版本，当前版本仍可在历史中查看。")}
          onCancel={() => setRestore(false)}
          onConfirm={async () => {
            setRestore(false);
            try {
              onRestore(
                await rpc<Prompt>("versions.restore", {
                  id: prompt.id,
                  version_id: selected.id,
                  revision: prompt.revision,
                }),
              );
            } catch (e) {
              const s = errorText(e);
              setError(s);
              onError(s);
            }
          }}
        />
      )}{" "}
    </>
  );
}

function HistoryPager({
  name,
  offset,
  total,
  onPage,
}: {
  name: string;
  offset: number;
  total: number;
  onPage: (offset: number) => void;
}) {
  const { t } = useI18n();
  return total > 50 ? (
    <div className="pagination">
      <button
        aria-label={t("{name}上一页", { name })}
        disabled={offset === 0}
        onClick={() => onPage(Math.max(0, offset - 50))}
      >
        {t("上一页")}
      </button>
      <span>
        {offset + 1}–{Math.min(offset + 50, total)} / {total}
      </span>
      <button
        aria-label={t("{name}下一页", { name })}
        disabled={offset + 50 >= total}
        onClick={() => onPage(offset + 50)}
      >
        {t("下一页")}
      </button>
    </div>
  ) : null;
}

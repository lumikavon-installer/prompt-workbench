import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { Archive, Copy, Heart, Save, Trash2 } from "lucide-react";
import { rpc, errorText } from "./api";
import { Field, formatDate } from "./components";
import type { Prompt } from "./types";
import { HistoryPanel } from "./HistoryPanel";
import { PromptBodyEditor } from "./PromptBodyEditor";
import { PromptOptimizer } from "./PromptOptimizer";
import { useI18n } from "./i18n";
function parseTags(value: string): string[] {
  return value.split(/[,，]/).map((tag) => tag.trim()).filter(Boolean);
}
interface Props {
  prompt: Prompt;
  categories: string[];
  onDirty: (d: boolean) => void;
  onBodyChange?: () => void;
  onSaved: (p: Prompt) => void;
  onError: (e: string) => void;
  onAction: (
    method: string,
    params: Record<string, unknown>,
    close?: boolean,
  ) => void;
  onDelete: () => void;
}
export function Editor({
  prompt,
  categories,
  onDirty,
  onBodyChange,
  onSaved,
  onError,
  onAction,
  onDelete,
}: Props) {
  const { t, locale } = useI18n();
  const [draft, setDraft] = useState(prompt),
    [tagText, setTagText] = useState(prompt.tags.join(", ")),
    [tab, setTab] = useState("edit"),
    [busy, setBusy] = useState(false),
    [error, setError] = useState("");
  const baseline = useRef(prompt);
  useLayoutEffect(() => {
    const previous = baseline.current;
    if (previous === prompt) return;
    // Merge server metadata without losing edits made while a request was in flight.
    setDraft((current) => {
      const next = { ...prompt };
      for (const key of ["title", "body", "description", "category", "scene"] as const) {
        if (current[key] !== previous[key]) Object.assign(next, { [key]: current[key] });
      }
      return next;
    });
    setTagText((current) => JSON.stringify(parseTags(current)) === JSON.stringify(previous.tags) ? prompt.tags.join(", ") : current);
    baseline.current = prompt;
  }, [prompt]);
  const dirty =
    JSON.stringify({
      ...draft,
      tags: parseTags(tagText),
    }) !== JSON.stringify(prompt);
  useEffect(() => {
    onDirty(dirty);
  }, [dirty, onDirty]);
  const update = <K extends keyof Prompt>(key: K, value: Prompt[K]) =>
    setDraft((d) => ({ ...d, [key]: value }));
  async function task<T>(action: () => Promise<T>): Promise<T | undefined> {
    setBusy(true);
    setError("");
    try {
      return await action();
    } catch (e) {
      setError(errorText(e));
      return undefined;
    } finally {
      setBusy(false);
    }
  }
  async function save() {
    const submitted = { ...draft, tags: parseTags(tagText) };
    const p = await task(() => rpc<Prompt>("prompts.update", submitted));
    if (p) {
      baseline.current = submitted;
      onSaved(p);
    }
  }
  useEffect(() => {
    function key(e: KeyboardEvent) {
      if ((e.ctrlKey || e.metaKey) && e.key === "s") {
        e.preventDefault();
        if (!e.isComposing && !document.querySelector('.modal[role="dialog"]') && dirty && !busy && draft.title.trim()) void save();
      }
    }
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  });
  return (
    <div className="editor">
      <header className="editor-heading">
        <div>
          <span className={`pill ${draft.scene}`}>
            {t(draft.scene === "image" ? "图片生成" : "文本创作")}
          </span>
          <span className="revision">
            {t("版本")} {prompt.revision} · {formatDate(prompt.updated_at, locale)}
          </span>
        </div>
        <div className="actions">
          <button
            className={`icon ${prompt.favorite ? "favorite" : ""}`}
            aria-label={t(prompt.favorite ? "取消收藏" : "收藏")}
            onClick={() =>
              onAction("prompts.update", {
                id: prompt.id,
                revision: prompt.revision,
                favorite: !prompt.favorite,
              })
            }
          >
            <Heart size={17} fill={prompt.favorite ? "currentColor" : "none"} />
          </button>
          <button
            className="icon"
            title={t("复制为新提示词")}
            aria-label={t("创建副本")}
            onClick={() => onAction("prompts.duplicate", { id: prompt.id })}
          >
            <Copy size={17} />
          </button>
          <button
            className="icon"
            aria-label={t(prompt.archived ? "取消归档" : "归档")}
            onClick={() =>
              onAction(
                prompt.archived ? "prompts.restore" : "prompts.archive",
                { id: prompt.id, revision: prompt.revision },
                true,
              )
            }
          >
            <Archive size={17} />
          </button>
          <button className="icon" aria-label={t("删除提示词")} onClick={onDelete}>
            <Trash2 size={17} />
          </button>
        </div>
      </header>
      <div className="title-block">
        <input
          className="title-input"
          aria-label={t("提示词标题")}
          placeholder={t("给提示词起个名字")}
          value={draft.title}
          onChange={(e) => update("title", e.target.value)}
        />
        <input
          className="description-input"
          aria-label={t("提示词描述")}
          placeholder={t("一句话说明用途，让下次更容易找到")}
          value={draft.description}
          onChange={(e) => update("description", e.target.value)}
        />
      </div>
      <div className="tabs" role="tablist" aria-label={t("提示词工作区")}>
        {[
          ["edit", t("编辑提示词")],
          ["history", t("版本与记录")],
        ].map(([id, label]) => (
          <button
            role="tab"
            aria-selected={tab === id}
            className={tab === id ? "active" : ""}
            key={id}
            onClick={() => setTab(id)}
          >
            {label}
          </button>
        ))}
      </div>
      {error && (
        <div className="error" role="alert">
          {error}
        </div>
      )}
      <div className="editor-content">
        <div role="tabpanel" aria-label={t("编辑提示词")} hidden={tab !== "edit"} inert={tab !== "edit"}>
            <div className="metadata-grid prompt-metadata">
              <Field label={t("所属分类")}>
                <select
                  value={draft.category}
                  onChange={(e) => update("category", e.target.value)}
                >
                  <option value="">{t("未分类")}</option>
                  {categories.map((c) => (
                    <option key={c}>{c}</option>
                  ))}
                </select>
              </Field>
              <Field label={t("使用场景")}>
                <select
                  value={draft.scene}
                  onChange={(e) =>
                    update("scene", e.target.value as "text" | "image")
                  }
                >
                  <option value="text">{t("文本创作")}</option>
                  <option value="image">{t("图片生成")}</option>
                </select>
              </Field>
              <Field label={t("标签 · 用逗号分隔")}>
              <input
                value={tagText}
                onChange={(e) => setTagText(e.target.value)}
                placeholder={t("例如：工作、写作、产品")}
              />
              </Field>
            </div>
            <div className="body-label">
              <span>
                {t("提示词正文")} <CopyButton text={draft.body} />
              </span>
              <div className="body-tools">
                <span className="character-count">{draft.body.length.toLocaleString(locale)} {t("字符")}</span>
                <PromptOptimizer body={draft.body} disabled={busy} onError={setError}
                  onApply={(body) => { onBodyChange?.(); update("body", body); }} />
              </div>
            </div>
            <PromptBodyEditor
              label={t("提示词正文")}
              value={draft.body}
              onChange={(body) => { onBodyChange?.(); update("body", body); }}
              onSave={() => { if (dirty && !busy && draft.title.trim()) void save(); }}
            />
        </div>
        {tab === "history" && (
          <HistoryPanel
            prompt={prompt}
            dirty={dirty}
            onRestore={onSaved}
            onError={onError}
          />
        )}
      </div>
      <footer className="editor-footer">
        <span className={dirty ? "unsaved" : "muted"}>
          {t(busy ? "正在处理…" : dirty ? "● 有未保存的修改" : "✓ 所有修改已保存")}
        </span>
        <button
          className="primary"
          disabled={busy || !dirty || !draft.title.trim()}
          onClick={() => void save()}
        >
          <Save size={16} />
          {t("保存修改")} <kbd>⌘ / Ctrl S</kbd>
        </button>
      </footer>
    </div>
  );
}

export function CopyButton({ text }: { text: string }) {
  const { t } = useI18n();
  const [status, setStatus] = useState<"复制" | "已复制" | "复制失败，请手动选择文本">("复制");
  return (
    <button
      className="text-button"
      onClick={async () => {
        try {
          await navigator.clipboard.writeText(text);
          setStatus("已复制");
        } catch {
          setStatus("复制失败，请手动选择文本");
        }
        setTimeout(() => setStatus("复制"), 2500);
      }}
    >
      {t(status)}
    </button>
  );
}

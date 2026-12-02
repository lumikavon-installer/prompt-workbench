import { useEffect, useId, useRef, useState, type KeyboardEvent as ReactKeyboardEvent } from "react";
import { Archive, Search } from "lucide-react";
import { rpc, errorText } from "./api";
import { Modal } from "./components";
import { useI18n } from "./i18n";
import type { Prompt } from "./types";

export function QuickSearch({ onClose, onOpen, onCopy }: { onClose: () => void; onOpen: (prompt: Prompt) => void; onCopy: (prompt: Prompt) => void }) {
  const { t } = useI18n();
  const input = useRef<HTMLInputElement>(null);
  const listId = useId();
  const [query, setQuery] = useState("");
  const [items, setItems] = useState<Prompt[]>([]);
  const [total, setTotal] = useState(0);
  const [offset, setOffset] = useState(0);
  const [active, setActive] = useState(0);
  const [busy, setBusy] = useState(true);
  const [error, setError] = useState("");
  const [attempt, setAttempt] = useState(0);
  useEffect(() => {
    // Let the enclosing modal establish its focus trap before focusing the input.
    const timer = setTimeout(() => input.current?.focus(), 0);
    return () => clearTimeout(timer);
  }, []);
  useEffect(() => {
    let disposed = false;
    setBusy(true);
    setError("");
    const timer = setTimeout(() => {
      void rpc<{ items: Prompt[]; total: number }>("prompts.list", {
        query, search_fields: "title_description", include_archived: true,
        limit: 50, offset, sort: "updated",
      }).then((result) => {
        if (disposed) return;
        setItems(result.items);
        setTotal(result.total);
        setActive(0);
      }).catch((reason) => {
        if (!disposed) { setItems([]); setError(errorText(reason)); }
      }).finally(() => { if (!disposed) setBusy(false); });
    }, 150);
    return () => { disposed = true; clearTimeout(timer); };
  }, [query, offset, attempt]);
  useEffect(() => {
    document.getElementById(`${listId}-${active}`)?.scrollIntoView?.({ block: "nearest" });
  }, [listId, active, items]);
  function page(next: number) {
    setOffset(next);
    setBusy(true);
    input.current?.focus();
  }
  function resultKey(event: ReactKeyboardEvent<HTMLInputElement | HTMLButtonElement>, index = active) {
    if (event.nativeEvent.isComposing || event.nativeEvent.keyCode === 229) return;
    if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "p") {
      event.preventDefault();
      input.current?.focus();
      input.current?.select();
      return;
    }
    if (busy || error || !items.length) return;
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      setActive((index + (event.key === "ArrowDown" ? 1 : -1) + items.length) % items.length);
      input.current?.focus();
    } else if (event.key === "Enter") {
      // Cancel the result button's native click so Enter always copies once.
      event.preventDefault();
      event.stopPropagation();
      if (event.repeat || event.altKey || event.shiftKey) return;
      if (event.ctrlKey || event.metaKey) onOpen(items[index]);
      else onCopy(items[index]);
    }
  }
  return <Modal title={t("全局快速搜索")} wide onClose={onClose}>
    <label className="search quick-search-input">
      <Search size={17} aria-hidden="true" />
      <input ref={input} role="combobox" aria-label={t("按名称和描述搜索")}
        aria-expanded="true" aria-controls={listId} aria-autocomplete="list"
        aria-activedescendant={!busy && !error && items[active] ? `${listId}-${active}` : undefined}
        placeholder={t("搜索名称或描述…")} value={query}
        onChange={(event) => { setQuery(event.target.value); setOffset(0); setActive(0); setBusy(true); }}
        onKeyDown={(event) => resultKey(event)} />
    </label>
    <p className="quick-search-hint">{t("搜索全部分类及归档提示词；↑ ↓ 选择，Enter 复制正文，Ctrl+Enter 打开，Esc 关闭。")}</p>
    {error && <div className="error" role="alert">{error}<button onClick={() => setAttempt((value) => value + 1)}>{t("重试")}</button></div>}
    <div className="quick-search-results" id={listId} role="listbox" aria-label={t("搜索结果")} aria-busy={busy}>
      {!busy && !error && items.map((prompt, index) => <button type="button" key={prompt.id} id={`${listId}-${index}`}
        role="option" aria-selected={index === active} tabIndex={-1}
        className={`quick-search-result${index === active ? " active" : ""}`}
        onFocus={() => setActive(index)} onKeyDown={(event) => resultKey(event, index)}
        onMouseMove={() => setActive(index)} onClick={() => onOpen(prompt)}>
        <span className="quick-search-result-heading"><strong>{prompt.title || t("未命名提示词")}</strong>
          <span>{prompt.category || t("未分类")}{prompt.archived && <Archive size={13} aria-label={t("已归档")} />}</span></span>
        <span className="quick-search-description">{prompt.description || t("暂无描述")}</span>
      </button>)}
    </div>
    <p role="status" className="quick-search-hint">{busy ? t("正在读取本地提示词…") : error ? "" : items.length ? t("{count} 个提示词", { count: total }) : t("没有找到匹配的提示词")}</p>
    {!busy && !error && total > 50 && <div className="pagination">
      <button disabled={offset === 0} onClick={() => page(Math.max(0, offset - 50))}>{t("上一页")}</button>
      <span>{offset + 1}–{Math.min(offset + 50, total)} / {total}</span>
      <button disabled={offset + 50 >= total} onClick={() => page(offset + 50)}>{t("下一页")}</button>
    </div>}
  </Modal>;
}

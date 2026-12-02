import { useCallback, useEffect, useRef, useState, type MouseEvent, type KeyboardEvent as ReactKeyboardEvent } from "react";
import { ContextMenu, type ContextMenuProps } from "./ContextMenu";
import {
  Archive,
  BookOpen,
  ChevronRight,
  Clock,
  Folder,
  Heart,
  Image,
  LayoutGrid,
  List,
  Plus,
  Search,
  Settings,
  SlidersHorizontal,
  Sparkles,
  Terminal,
  Text,
  Trash2,
} from "lucide-react";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { I18nProvider, useI18n } from "./i18n";
import { Titlebar } from "./Titlebar";
import { rpc, errorText, isDesktop } from "./api";
import { Confirm, Empty, Modal } from "./components";
import type { Prompt } from "./types";
import { Editor } from "./Editor";
import { SettingsPanel } from "./SettingsPanel";
import { QuickSearch } from "./QuickSearch";
export function App() {
  return <I18nProvider><Workbench /></I18nProvider>;
}
function Workbench() {
  const { t } = useI18n();
  const tRef = useRef(t);
  tRef.current = t;
  const [items, setItems] = useState<Prompt[]>([]),
    [categories, setCategories] = useState<string[]>([]),
    [selected, setSelected] = useState<Prompt | null>(null),
    [query, setQuery] = useState(""),
    [category, setCategory] = useState(""),
    [scene, setScene] = useState(""),
    [tag, setTag] = useState(""),
    [view, setView] = useState("all"),
    [offset, setOffset] = useState(0),
    [total, setTotal] = useState(0),
    [busy, setBusy] = useState(false),
    [error, setError] = useState(""),
    [notice, setNotice] = useState<{ message: string; failed?: boolean } | null>(null),
    [settings, setSettings] = useState(false),
    [categoryDialog, setCategoryDialog] = useState(false),
    [categoryName, setCategoryName] = useState(""),
    [confirm, setConfirm] = useState<{
      title: string;
      detail: string;
      action: () => void;
    } | null>(null);
  const [menu, setMenu] = useState<Omit<ContextMenuProps, "onClose"> | null>(null);
  const [listLayout, setListLayout] = useState<"list" | "grid">(() => localStorage.getItem("prompt.listLayout") === "grid" ? "grid" : "list");
  const [rename, setRename] = useState<{ name: string; value: string; origin?: HTMLElement } | null>(null);
  const [renameError, setRenameError] = useState("");
  const [categoryError, setCategoryError] = useState("");
  const [categoryBusy, setCategoryBusy] = useState(false);
  const categoryLock = useRef(false);
  const [editorEpoch, setEditorEpoch] = useState(0);
  const [quickSearch, setQuickSearch] = useState(false);
  const copyPending = useRef(false);
  useEffect(() => {
    if (!notice) return;
    const timer = setTimeout(() => setNotice(null), 3000);
    return () => clearTimeout(timer);
  }, [notice]);
  useEffect(() => {
    if (confirm || rename || settings || categoryDialog || quickSearch) setMenu(null);
  }, [confirm, rename, settings, categoryDialog, quickSearch]);
  const dirty = useRef(false);
  const draftVersion = useRef(0);
  useEffect(() => {
    const prevent = (event: Event) => event.preventDefault();
    document.addEventListener("contextmenu", prevent, true);
    return () => document.removeEventListener("contextmenu", prevent, true);
  }, []);
  const searchRef = useRef<HTMLInputElement>(null);
  const selectedRef = useRef(selected);
  selectedRef.current = selected;
  const request = useRef(0);
  const load = useCallback(async () => {
    if (!isDesktop()) return;
    const token = ++request.current;
    setBusy(true);
    try {
      const [list, cats] = await Promise.all([
        rpc<{ items: Prompt[]; total: number }>("prompts.list", {
          query,
          search_fields: "title_description",
          category: category || undefined,
          scene: scene || undefined,
          tag: tag || undefined,
          favorite: view === "favorites" ? true : undefined,
          archived: view === "archived",
          limit: 50,
          offset,
          sort: view === "recent" ? "recent" : "updated",
          recent: view === "recent" ? true : undefined,
        }),
        rpc<{ items: string[] }>("categories.list"),
      ]);
      if (token === request.current) {
        if (offset > 0 && offset >= list.total) {
          setOffset(Math.max(0, Math.floor((list.total - 1) / 50) * 50));
          return;
        }
        setItems(list.items);
        setTotal(list.total);
        setCategories(cats.items);
        setError("");
      }
    } catch (e) {
      if (token === request.current) setError(errorText(e));
    } finally {
      if (token === request.current) setBusy(false);
    }
  }, [query, category, scene, tag, view, offset]);
  useEffect(() => {
    setOffset(0);
  }, [query, category, scene, tag, view]);
  useEffect(() => {
    const t = setTimeout(() => void load(), 180);
    return () => clearTimeout(t);
  }, [load]);
  useEffect(() => {
    const f = (e: BeforeUnloadEvent) => {
      if (dirty.current) {
        e.preventDefault();
        e.returnValue = "";
      }
    };
    window.addEventListener("beforeunload", f);
    return () => window.removeEventListener("beforeunload", f);
  }, []);
  useEffect(() => {
    if (!isDesktop()) return;
    let cleanup: (() => void) | undefined;
    let disposed = false;
    const exit = () => {
      void rpc("desktop.exit").catch((e) => setError(errorText(e)));
    };
    listen("exit-requested", () => {
      if (dirty.current) {
        setConfirm({
          title: tRef.current("退出并放弃未保存的修改？"),
          detail: tRef.current("当前提示词的修改尚未保存。请取消并保存，或确认放弃后退出。"),
          action: exit,
        });
      } else exit();
    })
      .then((fn) => {
        if (disposed) fn();
        else cleanup = fn;
      })
      .catch(() => {});
    return () => {
      disposed = true;
      cleanup?.();
    };
  }, []);
  const guard = (action: () => void) => {
    if (dirty.current)
      setConfirm({
        title: t("放弃未保存的修改？"),
        detail: t("当前提示词的修改尚未保存。继续会丢失这些修改。"),
        action: () => {
          dirty.current = false;
          draftVersion.current++;
          setEditorEpoch((epoch) => epoch + 1);
          action();
        },
      });
    else action();
  };
  async function create() {
    const version = draftVersion.current;
    const prior = selectedRef.current;
    try {
      const p = await rpc<Prompt>("prompts.create", {
        title: t("未命名提示词"),
        body: "",
        description: "",
        category: category || "",
        scene: scene || "text",
        tags: [],
      });
      if (draftVersion.current === version && selectedRef.current === prior) {
        dirty.current = false;
        setSelected(p);
      }
      void load();
    } catch (e) {
      setError(errorText(e));
    }
  }
  const newPromptShortcut = useRef<() => void>(() => {});
  newPromptShortcut.current = () => guard(() => void create());
  useEffect(() => {
    function shortcut(event: KeyboardEvent) {
      const key = event.key.toLowerCase();
      if (
        !isDesktop() || event.defaultPrevented || event.isComposing ||
        !(event.ctrlKey || event.metaKey) || event.altKey || event.shiftKey ||
        (key !== "n" && key !== "p")
      ) return;
      // Override WebView/browser New Window and Print, including repeated keys.
      event.preventDefault();
      if (event.repeat || document.querySelector('.modal[role="dialog"], .context-menu[role="menu"]')) return;
      event.stopPropagation();
      if (key === "n") newPromptShortcut.current();
      else setQuickSearch(true);
    }
    // Capture before Monaco handles Ctrl+P as its own command palette.
    window.addEventListener("keydown", shortcut, true);
    return () => window.removeEventListener("keydown", shortcut, true);
  }, []);
  const saved = (p: Prompt) => {
    if (selectedRef.current?.id === p.id) {
      dirty.current = false;
      setSelected(p);
    }
    void load();
    setNotice({ message: t("已保存到本地") });
  };
  async function copyPrompt(prompt: Prompt) {
    if (copyPending.current) return;
    copyPending.current = true;
    try {
      await navigator.clipboard.writeText(prompt.body);
      setNotice({ message: t("已复制「{name}」的正文", { name: prompt.title || t("未命名提示词") }) });
      setQuickSearch(false);
    } catch {
      setNotice({ message: t("复制失败，请重试或打开提示词手动复制。"), failed: true });
    } finally {
      copyPending.current = false;
    }
  }
  async function mutate(
    method: string,
    params: Record<string, unknown>,
    close = false,
  ) {
    const prior = selectedRef.current;
    const version = draftVersion.current;
    try {
      const p = await rpc<Prompt>(method, params);
      const unchanged = draftVersion.current === version;
      if (selectedRef.current === prior && (params.id === prior?.id || method === "prompts.duplicate")) {
        if (unchanged && close) { dirty.current = false; setSelected(null); }
        else if (p?.id === prior?.id || (unchanged && method === "prompts.duplicate" && p?.id)) setSelected(p);
      }
      void load();
    } catch (e) {
      setError(errorText(e));
    }
  }
  function openPrompt(p: Prompt) {
    guard(() => {
      dirty.current = false;
      setSelected(p);
      void rpc("prompts.touch", { id: p.id }).catch(() => {});
    });
  }
  function promptAction(p: Prompt, method: string, close = false, extra = {}) {
    const action = () => void mutate(method, { id: p.id, revision: p.revision, ...extra }, close);
    if (selectedRef.current?.id === p.id || method === "prompts.duplicate") guard(action);
    else action();
  }
  function deletePrompt(p: Prompt) {
    setConfirm({
      title: t("永久删除此提示词？"),
      detail: t("提示词及关联记录将被永久删除，无法撤销。建议先导出备份，或改用归档。"),
      action: () => void mutate("prompts.delete", { id: p.id, revision: p.revision }, true),
    });
  }
  async function changeCategory(name: string, newName?: string) {
    const prior = selectedRef.current;
    if (categoryLock.current) return;
    categoryLock.current = true;
    setCategoryBusy(true);
    setCategoryError("");
    try {
      await rpc(newName === undefined ? "categories.delete" : "categories.rename",
        newName === undefined ? { name } : { name, new_name: newName });
      if (category === name) setCategory(newName || "");
      // Category operations retain prompts. Never remount a dirty or unrelated editor.
      if (prior?.category === name && selectedRef.current === prior) {
        const refreshed = await rpc<Prompt>("prompts.get", { id: prior.id });
        if (refreshed?.id === prior.id && selectedRef.current === prior) setSelected(refreshed);
      }
      setRename(null);
      void load();
    } catch (e) {
      if (newName !== undefined && rename) setRenameError(errorText(e));
      else if (categoryDialog && newName !== undefined) setCategoryError(errorText(e));
      else setError(errorText(e));
    } finally {
      categoryLock.current = false;
      setCategoryBusy(false);
    }
  }
  function deleteCategory(name: string) {
    setConfirm({
      title: t("删除分类「{name}」？", { name }),
      detail: t("分类下的提示词将保留并移至未分类。"),
      action: () => void changeCategory(name),
    });
  }
  function showMenu(event: MouseEvent<HTMLElement> | ReactKeyboardEvent<HTMLElement>, target: Prompt | string) {
    event.preventDefault();
    if (document.querySelector('.modal[role="dialog"]')) return;
    const origin = event.currentTarget;
    const rect = origin.getBoundingClientRect();
    const keyboard = "key" in event || ("clientX" in event && event.clientX === 0 && event.clientY === 0);
    const x = keyboard ? rect.left : (event as MouseEvent).clientX;
    const y = keyboard ? rect.bottom : (event as MouseEvent).clientY;
    if (typeof target === "string") {
      setMenu({ x, y, origin, label: `${t("分类操作")} · ${target}`, actions: [
        { label: t("筛选此分类"), action: () => setCategory(target) },
        { label: t("重命名"), action: () => { setRenameError(""); setRename({ name: target, value: target, origin }); } },
        { label: t("删除"), destructive: true, action: () => deleteCategory(target) },
      ] });
    } else {
      setMenu({ x, y, origin, label: `${t("提示词操作")} · ${target.title || t("未命名提示词")}`, actions: [
        { label: t("打开提示词"), action: () => openPrompt(target) },
        { label: t(target.favorite ? "取消收藏" : "收藏"), action: () => promptAction(target, "prompts.update", false, { favorite: !target.favorite }) },
        { label: t("创建副本"), action: () => promptAction(target, "prompts.duplicate") },
        { label: t(target.archived ? "取消归档" : "归档"), action: () => promptAction(target, target.archived ? "prompts.restore" : "prompts.archive", true) },
        { label: t("删除提示词"), destructive: true, action: () => deletePrompt(target) },
      ] });
    }
  }
  function menuKey(event: ReactKeyboardEvent<HTMLElement>, target: Prompt | string) {
    if (event.key === "ContextMenu" || (event.shiftKey && event.key === "F10")) showMenu(event, target);
  }
  const tags = [...new Set(items.flatMap((p) => p.tags))].sort();
  return (
    <div className="app">
      {isDesktop() && (["North", "South", "East", "West", "NorthEast", "NorthWest", "SouthEast", "SouthWest"] as const).map(direction =>
        <div key={direction} aria-hidden="true" className={`resize-handle resize-${direction.toLowerCase()}`}
          onMouseDown={event => { if (event.button === 0) void getCurrentWindow().startResizeDragging(direction).catch(e => setError(errorText(e))); }} />)}
      <aside className="sidebar">
        <div className="brand">
          <span className="brand-mark">
            提
          </span>
          <div>
            prompt<small>{t("你的提示词，井然有序")}</small>
          </div>
        </div>
        <button
          className="primary new-prompt"
          aria-keyshortcuts="Control+n Meta+n"
          title={`${t("新建提示词")} (Ctrl+N)`}
          onClick={() => guard(() => void create())}
          disabled={!isDesktop()}
        >
          <Plus size={17} />
          {t("新建提示词")} <kbd>Ctrl N</kbd>
        </button>
        <div className="nav-label">{t("工作空间")}</div>
        <nav>
          {[
            ["all", BookOpen, t("全部提示词")],
            ["favorites", Heart, t("我的收藏")],
            ["recent", Clock, t("最近使用")],
            ["archived", Archive, t("归档箱")],
          ].map(([key, Icon, label]) => {
            const I = Icon as typeof BookOpen;
            return (
              <button
                key={String(key)}
                className={view === key ? "nav active" : "nav"}
                onClick={() => {
                  setView(String(key));
                  setCategory("");
                }}
              >
                <I size={17} />
                {String(label)}
                {view === key && <span className="count">{total}</span>}
              </button>
            );
          })}
        </nav>
        <div className="nav-label section-label">
          {t("分类")}
          <button
            className="icon"
            aria-label={t("管理分类")}
            onClick={() => guard(() => setCategoryDialog(true))}
            disabled={!isDesktop()}
          >
            <Plus size={15} />
          </button>
        </div>
        <div className="categories">
          {categories.map((c) => (
            <button
              className={`nav ${category === c ? "active" : ""}`}
              key={c}
              onClick={() => setCategory(category === c ? "" : c)}
              onContextMenu={(event) => showMenu(event, c)}
              onKeyDown={(event) => menuKey(event, c)}
            >
              <Folder size={16} />
              <span>{c}</span>
            </button>
          ))}
          {!categories.length && (
            <p className="muted small">{t("创建分类，让灵感各就其位")}</p>
          )}
        </div>
        <div className="sidebar-bottom">
          <div className="local-status">
            <span />
            {t("本地优先 · 私密存储")}
          </div>
          <button
            className="nav"
            onClick={() => guard(() => setSettings(true))}
          >
            <Settings size={17} />
            {t("设置与数据")}
          </button>
          <div className="version">PROMPT / 0.1.0</div>
        </div>
      </aside>
      <main>
        <Titlebar onError={setError}>
          <span>
            {t("工作空间")} <ChevronRight size={14} />
            {category || ({ all: t("全部提示词"), favorites: t("我的收藏"), recent: t("最近使用"), archived: t("归档箱") } as Record<string, string>)[view]}
          </span>
        </Titlebar>
        <div className="workspace">
          <section className="library">
            <header className="library-heading">
              <div>
                <div className="eyebrow">YOUR PROMPT LIBRARY</div>
                <h1>
                  {category ||
                    (
                      {
                        all: t("全部提示词"),
                        favorites: t("我的收藏"),
                        recent: t("最近使用"),
                        archived: t("归档箱"),
                      } as Record<string, string>
                    )[view]}
                </h1>
                <p>{t("把好想法变成可复用的工作方式。")}</p>
              </div>
              <span className="total">{t("{count} 个提示词", { count: total })}</span>
            </header>
            <label className="search">
              <Search size={17} />
              <input
                aria-label={t("搜索提示词")}
                ref={searchRef}
                placeholder={t("搜索名称或描述…")}
                value={query}
                onChange={(e) => setQuery(e.target.value)}
              />
              {query && (
                <button
                  className="icon"
                  aria-label={t("清除搜索")}
                  onClick={() => setQuery("")}
                >
                  ×
                </button>
              )}
              <button className="quick-search-trigger" aria-label={t("全局快速搜索")} aria-keyshortcuts="Control+p Meta+p"
                title={`${t("全局快速搜索")} (Ctrl+P)`} disabled={!isDesktop()} onClick={() => setQuickSearch(true)}><kbd>Ctrl P</kbd></button>
            </label>
            <div className="filters">
              <SlidersHorizontal size={15} />
              <select
                aria-label={t("场景筛选")}
                value={scene}
                onChange={(e) => setScene(e.target.value)}
              >
                <option value="">{t("所有场景")}</option>
                <option value="text">{t("文本创作")}</option>
                <option value="image">{t("图片生成")}</option>
              </select>
              <input
                aria-label={t("标签筛选")}
                list="tag-options"
                placeholder={t("所有标签")}
                value={tag}
                onChange={(e) => setTag(e.target.value)}
              />
              <datalist id="tag-options">
                {tags.map((t) => (
                  <option key={t} value={t} />
                ))}
              </datalist>
              <div className="layout-toggle" role="group" aria-label={t("视图模式")}>
                {([['list', List, '列表视图'], ['grid', LayoutGrid, '网格视图']] as const).map(([mode, Icon, label]) => (
                  <button key={mode} type="button" className="icon" aria-label={t(label)} title={t(label)} aria-pressed={listLayout === mode}
                    onClick={() => { setListLayout(mode); localStorage.setItem("prompt.listLayout", mode); }}><Icon size={16} /></button>
                ))}
              </div>
            </div>
            {error && (
              <div role="alert" className="error">
                {error}
                <button onClick={() => void load()}>{t("重试")}</button>
              </div>
            )}
            {!isDesktop() ? (
              <Empty
                title={t("请打开桌面工作台")}
                detail={t("此页面是界面预览。本地提示词数据库、版本历史与模型调用需要桌面应用。")}
              />
            ) : busy ? (
              <div className="loading" role="status">
                {t("正在读取本地提示词…")}
              </div>
            ) : !items.length ? (
              <Empty
                title={(query || category || scene || tag || view !== "all") ? t("没有找到匹配的提示词") : t("从一个好提示词开始")}
                detail={
                  (query || category || scene || tag || view !== "all")
                    ? t("试试其他关键词或清除筛选条件。")
                    : t("保存灵感、填入变量，再把结果打磨得更好。")
                }
              >
                <button onClick={() => guard(() => void create())}>
                  <Plus size={16} />
                  {t("创建提示词")}
                </button>
              </Empty>
            ) : (
              <div className={`prompt-list ${listLayout === "grid" ? "grid-view" : ""}`}>
                {items.map((p) => (
                  <button
                    key={p.id}
                    className={`prompt-card ${selected?.id === p.id ? "selected" : ""}`}
                    onClick={() => openPrompt(p)}
                    onContextMenu={(event) => showMenu(event, p)}
                    onKeyDown={(event) => menuKey(event, p)}
                  >
                    <div className="card-top">
                      <span className={`scene-icon ${p.scene}`}>
                        {p.scene === "image" ? (
                          <Image size={18} />
                        ) : (
                          <Text size={18} />
                        )}
                      </span>
                      <h3>{p.title || t("未命名提示词")}</h3>
                      <span className="card-category">
                        {p.category || t("未分类")}
                      </span>
                      {p.favorite && (
                        <Heart
                          className="favorite"
                          size={14}
                          fill="currentColor"
                        />
                      )}
                    </div>
                    <p>
                      {p.description ||
                        p.body ||
                        t("添加内容，开始构建你的提示词")}
                    </p>
                    <div className="card-footer">
                      <div>
                        {p.tags.slice(0, 3).map((t) => (
                          <span className="tag" key={t}>
                            {t}
                          </span>
                        ))}
                      </div>
                      <span>v{p.revision}</span>
                    </div>
                  </button>
                ))}
              </div>
            )}
            {total > 50 && (
              <div className="pagination">
                <button
                  disabled={busy || offset === 0}
                  onClick={() => setOffset(Math.max(0, offset - 50))}
                >
                  {t("上一页")}
                </button>
                <span>
                  {offset + 1}–{Math.min(offset + 50, total)} / {total}
                </span>
                <button
                  disabled={busy || offset + 50 >= total}
                  onClick={() => setOffset(offset + 50)}
                >
                  {t("下一页")}
                </button>
              </div>
            )}
            <div className="library-foot">
              <Terminal size={14} />
              {t("数据保存在此设备，正文优化使用已配置的模型服务")}
            </div>
          </section>
          <section className="detail" onChangeCapture={() => { draftVersion.current++; }}>
            {selected ? (
              <Editor
                key={`${selected.id}:${editorEpoch}`}
                prompt={selected}
                categories={categories}
                onDirty={(d) => {
                  dirty.current = d;
                }}
                onBodyChange={() => { draftVersion.current++; }}
                onSaved={saved}
                onError={setError}
                onAction={(method, params, close) =>
                  guard(() => void mutate(method, params, close))
                }
                onDelete={() => deletePrompt(selected)}
              />
            ) : (
              <Empty
                title={t("好提示词，值得认真打磨")}
                detail={t("选择一个提示词，编辑正文或查看版本历史。")}
              >
                <div className="empty-features">
                  <span>
                    <Sparkles size={16} />
                    {t("专注编辑")}
                  </span>
                  <span>
                    <Clock size={16} />
                    {t("版本追踪")}
                  </span>
                  <span>
                    <Terminal size={16} />
                    {t("本地存储")}
                  </span>
                </div>
              </Empty>
            )}
          </section>
        </div>
      </main>
      {notice && (
        <div className={`toast${notice.failed ? " toast-error" : ""}`} role="status" aria-live="polite" aria-atomic="true">
          {notice.failed ? "×" : "✓"} {notice.message}
        </div>
      )}
      {menu && !confirm && !rename && !settings && !categoryDialog && !quickSearch && <ContextMenu {...menu} onClose={() => setMenu(null)} />}
      {quickSearch && <QuickSearch onClose={() => setQuickSearch(false)} onCopy={(prompt) => void copyPrompt(prompt)} onOpen={(prompt) => {
        setQuickSearch(false);
        openPrompt(prompt);
      }} />}
      {rename && !confirm && (
        <Modal title={`${t("重命名")} · ${rename.name}`} onClose={() => setRename(null)} returnFocus={rename.origin}>
          {renameError && <p className="error" role="alert">{renameError}</p>}
          <form onSubmit={(event) => {
            event.preventDefault();
            const action = () => void changeCategory(rename.name, rename.value.trim());
            if (selectedRef.current?.category === rename.name) guard(action);
            else action();
          }}>
            <input autoFocus required aria-label={t("分类名称")} value={rename.value}
              onChange={(event) => { setRenameError(""); setRename({ ...rename, value: event.target.value }); }} />
            <footer>
              <button type="button" onClick={() => setRename(null)}>{t("取消")}</button>
              <button className="primary" disabled={!rename.value.trim() || rename.value === rename.name}>{t("重命名")}</button>
            </footer>
          </form>
        </Modal>
      )}
      {confirm && (
        <Confirm
          title={confirm.title}
          detail={confirm.detail}
          onCancel={() => setConfirm(null)}
          onConfirm={() => {
            const action = confirm.action;
            setConfirm(null);
            action();
          }}
        />
      )}
      {settings && (
        <Modal title={t("设置与数据")} wide onClose={() => setSettings(false)}>
          <SettingsPanel
            onImported={() => {
              setSelected(null);
              void load();
            }}
          />
        </Modal>
      )}
      {categoryDialog && (
        <Modal title={t("管理分类")} onClose={() => setCategoryDialog(false)}>
          {categoryError && <p className="error" role="alert">{categoryError}</p>}
          <fieldset disabled={categoryBusy} style={{ border: 0, padding: 0, margin: 0, minWidth: 0 }}>
          <form
            onSubmit={async (e) => {
              e.preventDefault();
              if (categoryLock.current || !categoryName.trim()) return;
              categoryLock.current = true;
              setCategoryBusy(true);
              setCategoryError("");
              try {
                await rpc("categories.create", { name: categoryName.trim() });
                setCategoryName("");
                void load();
              } catch (e) {
                setCategoryError(errorText(e));
              } finally {
                categoryLock.current = false;
                setCategoryBusy(false);
              }
            }}
          >
            <div className="inline">
              <input
                required
                aria-label={t("分类名称")}
                placeholder={t("输入新分类名称")}
                value={categoryName}
                onChange={(e) => setCategoryName(e.target.value)}
              />
              <button className="primary" disabled={categoryBusy || !categoryName.trim()}>{t("添加")}</button>
            </div>
          </form>
          <div className="category-management">
            {categories.map((c) => (
              <CategoryRow
                key={c}
                name={c}
                onRename={(name) => {
                  const action = () => void changeCategory(c, name);
                  if (selectedRef.current?.category === c) guard(action);
                  else action();
                }}
                onDelete={() => {
                  setCategoryDialog(false);
                  deleteCategory(c);
                }}
              />
            ))}
          </div>
          </fieldset>
        </Modal>
      )}
    </div>
  );
}
function CategoryRow({
  name,
  onRename,
  onDelete,
}: {
  name: string;
  onRename: (name: string) => void;
  onDelete: () => void;
}) {
  const { t } = useI18n();
  const [value, setValue] = useState(name);
  return (
    <div className="inline category-row">
      <Folder size={16} />
      <input
        aria-label={t("重命名 {name}", { name })}
        value={value}
        onChange={(e) => setValue(e.target.value)}
      />
      <button
        disabled={!value.trim() || value === name}
        onClick={() => onRename(value)}
      >
        {t("重命名")}
      </button>
      <button
        className="icon"
        aria-label={t("删除分类 {name}", { name })}
        onClick={onDelete}
      >
        <Trash2 size={16} />
      </button>
    </div>
  );
}

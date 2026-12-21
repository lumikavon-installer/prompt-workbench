import { useEffect, useRef, type Ref } from "react";
import { ListChecks, Trash2 } from "lucide-react";
import { useI18n } from "./i18n";

export const MAX_BULK_DELETE = 4_000;

export function LibrarySelection({ active, count, pageCount, pageSelected, pending, toggleRef, onToggle, onPage, onDelete }: {
  active: boolean;
  count: number;
  pageCount: number;
  pageSelected: number;
  pending: boolean;
  toggleRef: Ref<HTMLButtonElement>;
  onToggle: () => void;
  onPage: (checked: boolean) => void;
  onDelete: () => void;
}) {
  const { t } = useI18n();
  const pageCheckbox = useRef<HTMLInputElement>(null);
  useEffect(() => {
    if (pageCheckbox.current) pageCheckbox.current.indeterminate = pageSelected > 0 && pageSelected < pageCount;
  }, [active, pageSelected, pageCount]);
  return <div className="library-selection">
    <button ref={toggleRef} type="button" aria-pressed={active} disabled={pending} onClick={onToggle}>
      <ListChecks size={15} aria-hidden="true" /> {t(active ? "退出多选" : "多选")}
    </button>
    {active && <>
      <label>
        <input ref={pageCheckbox} type="checkbox" disabled={pending || !pageCount}
          checked={pageCount > 0 && pageSelected === pageCount} onChange={(event) => onPage(event.target.checked)} />
        {t("选择当前页")}
      </label>
      <span role="status">
        {t("已选择 {count} 项", { count })}
        {count > MAX_BULK_DELETE && ` · ${t("一次最多删除 {count} 项", { count: MAX_BULK_DELETE })}`}
      </span>
      <button type="button" className="danger" disabled={pending || !count || count > MAX_BULK_DELETE} onClick={onDelete}>
        <Trash2 size={15} aria-hidden="true" /> {t("删除所选")}
      </button>
    </>}
  </div>;
}

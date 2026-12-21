import { useEffect, useRef, type ReactNode } from "react";
import { X } from "lucide-react";
import { useI18n, type Locale } from "./i18n";
export function Modal({
  title,
  children,
  onClose,
  closeDisabled = false,
  wide = false,
  returnFocus,
}: {
  title: string;
  children: ReactNode;
  onClose: () => void;
  closeDisabled?: boolean;
  wide?: boolean;
  returnFocus?: HTMLElement | null;
}) {
  const { t } = useI18n();
  const ref = useRef<HTMLDivElement>(null);
  const closeRef = useRef<(() => void) | null>(onClose);
  closeRef.current = closeDisabled ? null : onClose;
  useEffect(() => {
    const prior = returnFocus ?? document.activeElement as HTMLElement | null;
    const node = ref.current;
    node?.focus();
    function key(e: KeyboardEvent) {
      // Only the dialog containing the event owns its focus trap. A nested
      // model-test confirmation must not also trigger the settings dialog.
      const target = e.target instanceof Element ? e.target : document.activeElement;
      if (!node || target?.closest('[role="dialog"]') !== node) return;
      if (e.key === "Escape") closeRef.current?.();
      if (e.key === "Tab" && node) {
        const list = Array.from(
          node.querySelectorAll<HTMLElement>(
            'button,input,textarea,select,[tabindex="0"]',
          ),
        ).filter((x) =>
          !x.matches(':disabled, input[type="hidden"]') && x.tabIndex >= 0 &&
          !x.closest('[hidden], [inert], [aria-hidden="true"]') &&
          x.closest('[role="dialog"]') === node,
        );
        const first = list[0],
          last = list[list.length - 1];
        if (e.shiftKey && (document.activeElement === first || document.activeElement === node)) {
          e.preventDefault();
          last?.focus();
        } else if (!e.shiftKey && (document.activeElement === last || document.activeElement === node)) {
          e.preventDefault();
          first?.focus();
        }
      }
    }
    document.addEventListener("keydown", key);
    return () => {
      document.removeEventListener("keydown", key);
      if (prior?.isConnected && prior !== document.body && !prior.matches(":disabled") && !prior.closest("[hidden], [inert]")) {
        prior.focus();
      } else {
        const dialogs = document.querySelectorAll<HTMLElement>('.modal[role="dialog"]');
        dialogs[dialogs.length - 1]?.focus();
      }
    };
  }, []);
  return (
    <div className="modal-backdrop">
      <div
        ref={ref}
        tabIndex={-1}
        role="dialog"
        aria-modal="true"
        aria-label={title}
        className={`modal ${wide ? "wide" : ""}`}
      >
        <header>
          <h2>{title}</h2>
          <button className="icon" onClick={onClose} aria-label={t("关闭")} disabled={closeDisabled}>
            <X size={18} />
          </button>
        </header>
        {children}
      </div>
    </div>
  );
}
export function Empty({
  title,
  detail,
  children,
}: {
  title: string;
  detail: string;
  children?: ReactNode;
}) {
  return (
    <div className="empty">
      <div className="empty-symbol">✦</div>
      <h2>{title}</h2>
      <p>{detail}</p>
      {children}
    </div>
  );
}
export function Field({
  label,
  children,
}: {
  label: string;
  children: ReactNode;
}) {
  return (
    <label className="field">
      <span>{label}</span>
      {children}
    </label>
  );
}
export function Confirm({
  title,
  detail,
  onConfirm,
  onCancel,
}: {
  title: string;
  detail: string;
  onConfirm: () => void;
  onCancel: () => void;
}) {
  const { t } = useI18n();
  return (
    <Modal title={title} onClose={onCancel}>
      <p>{detail}</p>
      <footer>
        <button onClick={onCancel}>{t("取消")}</button>
        <button className="danger" onClick={onConfirm}>
          {t("确认")}
        </button>
      </footer>
    </Modal>
  );
}
export function formatDate(v: string, locale: Locale = "zh-CN") {
  return v
    ? new Date(v).toLocaleString(locale, {
        month: "2-digit",
        day: "2-digit",
        hour: "2-digit",
        minute: "2-digit",
      })
    : "—";
}

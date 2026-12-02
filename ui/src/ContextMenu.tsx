import { useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import "./context-menu.css";

export interface ContextMenuAction {
  label: string;
  action: () => void;
  destructive?: boolean;
}
export interface ContextMenuProps {
  x: number;
  y: number;
  label: string;
  origin: HTMLElement;
  actions: ContextMenuAction[];
  onClose: () => void;
}

export function ContextMenu({ x, y, label, origin, actions, onClose }: ContextMenuProps) {
  const ref = useRef<HTMLDivElement>(null);
  const close = useRef(onClose);
  close.current = onClose;
  const [position, setPosition] = useState({ left: x, top: y });
  useLayoutEffect(() => {
    const node = ref.current!;
    const rect = node.getBoundingClientRect();
    setPosition({
      left: Math.max(4, Math.min(x, window.innerWidth - rect.width - 4)),
      top: Math.max(4, Math.min(y, window.innerHeight - rect.height - 4)),
    });
    node.querySelector<HTMLButtonElement>('[role="menuitem"]')?.focus();
    const dismiss = () => close.current();
    const scroll = (event: Event) => {
      if (!node.contains(event.target as Node)) dismiss();
    };
    function outside(event: PointerEvent) {
      if (node.contains(event.target as Node)) return;
      if (event.button !== 0) {
        dismiss();
        return;
      }
      // Consume the entire outside gesture, rather than clicking a control behind the menu.
      event.preventDefault();
      event.stopImmediatePropagation();
      const swallow = (click: MouseEvent) => {
        click.preventDefault();
        click.stopImmediatePropagation();
      };
      document.addEventListener("click", swallow, { capture: true, once: true });
      window.setTimeout(() => document.removeEventListener("click", swallow, true), 500);
      dismiss();
    }
    function key(event: KeyboardEvent) {
      const buttons = Array.from(node.querySelectorAll<HTMLButtonElement>('[role="menuitem"]'));
      const index = buttons.indexOf(document.activeElement as HTMLButtonElement);
      let next: number | undefined;
      if (event.key === "ArrowDown") next = (index + 1) % buttons.length;
      if (event.key === "ArrowUp") next = (index - 1 + buttons.length) % buttons.length;
      if (event.key === "Home") next = 0;
      if (event.key === "End") next = buttons.length - 1;
      if (next !== undefined) {
        event.preventDefault();
        event.stopImmediatePropagation();
        buttons[next]?.focus();
      } else if (event.key === "Enter" || event.key === " ") {
        event.preventDefault();
        event.stopImmediatePropagation();
        buttons[index]?.click();
      } else if (event.key === "Escape") {
        event.preventDefault();
        event.stopImmediatePropagation();
        dismiss();
      } else if (event.key === "Tab") {
        dismiss();
      } else if ((event.ctrlKey || event.metaKey) && ["n", "p", "s"].includes(event.key.toLowerCase())) {
        event.preventDefault();
        event.stopImmediatePropagation();
      }
    }
    document.addEventListener("pointerdown", outside, true);
    window.addEventListener("keydown", key, true);
    window.addEventListener("blur", dismiss);
    window.addEventListener("resize", dismiss);
    document.addEventListener("scroll", scroll, true);
    return () => {
      document.removeEventListener("pointerdown", outside, true);
      window.removeEventListener("keydown", key, true);
      window.removeEventListener("blur", dismiss);
      window.removeEventListener("resize", dismiss);
      document.removeEventListener("scroll", scroll, true);
      if (origin.isConnected && (node.contains(document.activeElement) || document.activeElement === document.body)) origin.focus();
    };
  }, [x, y, origin]);
  return createPortal(
    <div ref={ref} role="menu" aria-label={label} className="context-menu" style={position}>
      <div className="context-menu-label" aria-hidden="true">{label}</div>
      {actions.map(({ label: text, action, destructive }) => (
        <button key={text} type="button" role="menuitem" tabIndex={-1} className={destructive ? "context-menu-danger" : undefined}
          onClick={() => { onClose(); action(); }}>{text}</button>
      ))}
    </div>, document.body,
  );
}

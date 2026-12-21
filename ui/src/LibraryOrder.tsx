import { useLayoutEffect, useRef, useState, type DragEvent, type KeyboardEvent } from "react";
import { GripVertical } from "lucide-react";
import { useI18n } from "./i18n";

export type OrderPosition = "before" | "after";
type Move = (source: string, target: string, position: OrderPosition) => void;

export function useLibraryOrder(kind: "category" | "prompt", order: string[], enabled: boolean, move: Move, horizontal = false) {
  const mime = `application/x-prompt-workbench-${kind}`;
  const source = useRef<string | null>(null);
  const keyboardGrip = useRef<HTMLButtonElement | null>(null);
  const [target, setTarget] = useState<{ id: string; position: OrderPosition } | null>(null);
  useLayoutEffect(() => {
    if (!enabled) return;
    const grip = keyboardGrip.current;
    keyboardGrip.current = null;
    if (grip?.isConnected && document.activeElement === document.body) grip.focus();
  }, [enabled]);
  function clear() {
    source.current = null;
    setTarget(null);
  }
  function positionAt(event: DragEvent<HTMLDivElement>): OrderPosition {
    const rect = event.currentTarget.getBoundingClientRect();
    const before = horizontal ? event.clientX < rect.left + rect.width / 2 : event.clientY < rect.top + rect.height / 2;
    return before ? "before" : "after";
  }
  function accepts(event: DragEvent<HTMLDivElement>, id: string) {
    return enabled && source.current !== null && source.current !== id && event.dataTransfer.types.includes(mime);
  }
  return {
    row(id: string) {
      return {
        "data-drop": enabled && target?.id === id ? target.position : undefined,
        onDragOver(event: DragEvent<HTMLDivElement>) {
          if (!accepts(event, id)) return;
          event.preventDefault();
          event.dataTransfer.dropEffect = "move";
          const position = positionAt(event);
          if (target?.id !== id || target.position !== position) setTarget({ id, position });
        },
        onDragLeave(event: DragEvent<HTMLDivElement>) {
          if (event.relatedTarget instanceof Node && event.currentTarget.contains(event.relatedTarget)) return;
          setTarget((current) => current?.id === id ? null : current);
        },
        onDrop(event: DragEvent<HTMLDivElement>) {
          if (!accepts(event, id)) return;
          event.preventDefault();
          const dragged = event.dataTransfer.getData(mime);
          const valid = dragged === source.current && order.includes(dragged);
          clear();
          if (valid) move(dragged, id, positionAt(event));
        },
      };
    },
    grip(id: string) {
      return {
        draggable: enabled,
        "aria-disabled": !enabled,
        onDragStart(event: DragEvent<HTMLButtonElement>) {
          if (!enabled) { event.preventDefault(); return; }
          source.current = id;
          event.dataTransfer.setData(mime, id);
          event.dataTransfer.effectAllowed = "move";
        },
        onDragEnd: clear,
        onKeyDown(event: KeyboardEvent<HTMLButtonElement>) {
          const step = event.key === "ArrowUp" ? -1 : event.key === "ArrowDown" ? 1 : 0;
          if (!enabled || !step || event.ctrlKey || event.metaKey || event.altKey || event.shiftKey) return;
          event.preventDefault();
          if (event.repeat) return;
          const neighbor = order[order.indexOf(id) + step];
          if (neighbor === undefined) return;
          if (document.activeElement === event.currentTarget) keyboardGrip.current = event.currentTarget;
          move(id, neighbor, step < 0 ? "before" : "after");
        },
      };
    },
  };
}

export function OrderGrip({ name, ...props }: { name: string } & ReturnType<ReturnType<typeof useLibraryOrder>["grip"]>) {
  const { t } = useI18n();
  return <button {...props} type="button" className="icon order-grip"
    aria-label={t("调整顺序")} aria-keyshortcuts="ArrowUp ArrowDown"
    title={t("拖动或按上下方向键调整「{name}」的顺序", { name })}>
    <GripVertical size={15} aria-hidden="true" />
  </button>;
}

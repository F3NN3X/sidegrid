import { type KeyboardEvent, type PointerEvent, useRef, useState } from "react";
import { Icon } from "../../ui/icon.tsx";
import styles from "./edge.module.css";
import { keep, kept } from "./kept.ts";

const STEP = 16;
/** Pulled this far under the least width, the side closes. */
const FAR = 70;

interface Limits {
  /** What its width is kept under. */
  name: string;
  usual: number;
  least: number;
  most: number;
}

export interface Side extends Limits {
  width: number;
  open: boolean;
  setWidth: (width: number) => void;
  setOpen: (open: boolean) => void;
}

/** A side that can be pulled wider and folded away. Its width is kept on this PC, and it is open at the start. */
export function useSide(limits: Limits): Side {
  const { name, usual, least, most } = limits;
  const [width, setWidth] = useState(() => {
    const before = Number(kept(`width.${name}`));
    return before >= least && before <= most ? before : usual;
  });
  const [open, setOpen] = useState(true);
  return { ...limits, width, open, setWidth, setOpen };
}

/**
 * The edge between a side and the middle. Pull it, or use the arrow keys. Twice: the usual width. Pulled far in, the side closes. Escape
 * puts it back as it was.
 */
export function Edge({ side, at, label }: { side: Side; at: "left" | "right"; label: string }) {
  const { name, usual, least, most, width, open, setWidth, setOpen } = side;
  /** While it is pulled: from where, and how wide the side really was. In a small window that is less than it would like. */
  const pulled = useRef<{ x: number; from: number; width: number }>(undefined);
  const button = useRef<HTMLButtonElement>(null);
  const [isPulled, setPulled] = useState(false);
  const within = (next: number) => Math.round(Math.min(most, Math.max(least, next)));
  const set = (next: number) => {
    setWidth(within(next));
    keep(`width.${name}`, String(within(next)));
  };
  const shown = (line: Element) => line.closest("[data-side]")?.getBoundingClientRect().width ?? width;

  const down = (event: PointerEvent<HTMLDivElement>) => {
    if (event.button !== 0) return;
    event.currentTarget.setPointerCapture(event.pointerId);
    pulled.current = { x: event.clientX, from: shown(event.currentTarget), width };
    setPulled(true);
  };
  const move = (event: PointerEvent) => {
    if (!pulled.current) return;
    const { x, from } = pulled.current;
    const next = from + (event.clientX - x) * (at === "left" ? 1 : -1);
    const isOpen = next > least - FAR;
    setOpen(isOpen);
    // Pulled shut, it opens again as wide as it was. Some sides are gone with that, and hear nothing more.
    setWidth(isOpen ? within(next) : pulled.current.width);
  };
  const up = () => {
    if (!pulled.current) return;
    if (open) set(width);
    else button.current?.focus();
    pulled.current = undefined;
    setPulled(false);
  };
  const back = () => {
    if (!pulled.current) return;
    setWidth(pulled.current.width);
    setOpen(true);
    pulled.current = undefined;
    setPulled(false);
  };
  const key = (event: KeyboardEvent) => {
    if (event.key === "Escape") return back();
    const way = { ArrowLeft: -1, ArrowRight: 1 }[event.key];
    if (way) {
      event.preventDefault();
      set(shown(event.currentTarget) + way * STEP * (at === "left" ? 1 : -1));
    }
    if (event.key === "Enter") {
      // The line goes with the side, and the button stays.
      event.preventDefault();
      setOpen(!open);
      button.current?.focus();
    }
  };
  const isOut = (at === "left") === open;
  return (
    <div className={`${styles.edge} ${styles[at]}`} data-open={open}>
      {/* biome-ignore lint/a11y/useSemanticElements: a line of the browser can't be pulled. */}
      <div
        role="separator"
        tabIndex={0}
        aria-orientation="vertical"
        aria-label={label}
        aria-valuemin={least}
        aria-valuemax={most}
        aria-valuenow={open ? width : 0}
        className={isPulled ? styles.pulled : undefined}
        onPointerDown={down}
        onPointerMove={move}
        onPointerUp={up}
        onPointerCancel={back}
        onDoubleClick={() => set(usual)}
        onKeyDown={key}
      />
      <button
        ref={button}
        type="button"
        aria-label={open ? "Fold it away" : "Show it again"}
        data-tip={open ? "Fold it away" : "Show it again"}
        onClick={() => setOpen(!open)}
      >
        <Icon name={isOut ? "left" : "right"} />
      </button>
    </div>
  );
}

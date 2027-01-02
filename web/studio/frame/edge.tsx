import { type KeyboardEvent, type PointerEvent, useRef, useState, useSyncExternalStore } from "react";
import { Button } from "../../ui/button.tsx";
import styles from "./edge.module.css";
import { keep, kept } from "./kept.ts";

const STEP = 16;
/** Pulled this far under the least width, the side closes. */
const FAR = 70;

interface Limits {
  /** What its width is kept under. */
  name: string;
  /** How wide it is until the user pulls it: in a usual window, and in a small one. */
  usual: readonly [number, number?];
  least: number;
  most: number;
}

export interface Side extends Omit<Limits, "usual"> {
  width: number;
  open: boolean;
  /** Undefined: as wide as it usually is. */
  setWidth: (width: number | undefined) => void;
  setOpen: (open: boolean) => void;
}

/** Where the gaps get smaller too (frame.module.css). */
const SMALL = matchMedia("(max-width: 1040px)");
const listen = (call: () => void) => {
  SMALL.addEventListener("change", call);
  return () => SMALL.removeEventListener("change", call);
};

/** A side that can be pulled wider and folded away. Its width is kept on this PC once it was pulled, and it is open at the start. */
export function useSide(limits: Limits): Side {
  const { name, usual, least, most } = limits;
  const [own, setWidth] = useState(() => {
    const before = Number(kept(`width.${name}`));
    return before >= least && before <= most ? before : undefined;
  });
  const [open, setOpen] = useState(true);
  const isSmall = useSyncExternalStore(listen, () => SMALL.matches);
  const width = own ?? ((isSmall && usual[1]) || usual[0]);
  return { name, least, most, width, open, setWidth, setOpen };
}

/**
 * The edge between a side and the middle. Pull it, or use the arrow keys. Twice: the usual width. Pulled far in, the side closes. Escape
 * puts it back as it was. In the head of the side is a button that folds it away. `hasClose`: it has one of its own that closes it.
 */
export function Edge(props: { side: Side; at: "left" | "right"; label: string; hasClose?: boolean }) {
  const { side, at, label, hasClose = false } = props;
  const { name, least, most, width, open, setWidth, setOpen } = side;
  /** While it is pulled: from where, and how wide the side really was. In a small window that is less than it would like. */
  const pulled = useRef<{ x: number; from: number; width: number; hasMoved?: boolean }>(undefined);
  const button = useRef<HTMLButtonElement>(null);
  const [isPulled, setPulled] = useState(false);
  const within = (next: number) => Math.round(Math.min(most, Math.max(least, next)));
  const set = (next: number) => {
    setWidth(within(next));
    keep(`width.${name}`, String(within(next)));
  };
  const reset = () => {
    setWidth(undefined);
    keep(`width.${name}`, "");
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
    const { x, from, hasMoved } = pulled.current;
    if (!hasMoved && event.clientX === x) return;
    pulled.current.hasMoved = true;
    const next = from + (event.clientX - x) * (at === "left" ? 1 : -1);
    const isOpen = next > least - FAR;
    setOpen(isOpen);
    // Pulled shut, it opens again as wide as it was. Some sides are gone with that, and hear nothing more.
    setWidth(isOpen ? within(next) : pulled.current.width);
  };
  const up = () => {
    if (!pulled.current) return;
    // A press alone says nothing of how wide it should be.
    if (open && pulled.current.hasMoved) set(width);
    else if (!open) button.current?.focus();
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
  const where = `${styles.edge} ${styles[at]}`;
  const words = open ? "Collapse pane" : "Show pane";
  return (
    <>
      {/* biome-ignore lint/a11y/useSemanticElements: a line of the browser can't be pulled. */}
      <div
        role="separator"
        tabIndex={0}
        aria-orientation="vertical"
        aria-label={label}
        aria-valuemin={least}
        aria-valuemax={most}
        aria-valuenow={open ? width : 0}
        data-open={open}
        className={isPulled ? `${where} ${styles.pulled}` : where}
        onPointerDown={down}
        onPointerMove={move}
        onPointerUp={up}
        onPointerCancel={back}
        onDoubleClick={reset}
        onKeyDown={key}
      />
      {!hasClose && (
        <Button
          ref={button}
          kind="bare"
          icon={isOut ? "left" : "right"}
          tip={words}
          data-open={open}
          className={`${styles.fold} ${styles[at]}`}
          onClick={() => setOpen(!open)}
        />
      )}
    </>
  );
}

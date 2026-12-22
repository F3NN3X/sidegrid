import { type PointerEvent, useEffect, useRef, useState } from "react";
import styles from "./carry.module.css";

/** px a press may move and still is one. */
const STILL = 6;
/** So near the edge of what is scrolled, it goes on, by so many px each time it is drawn. */
const [NEAR, STEP] = [70, 14];

/** What something is let go on: a display or another screen, by its id. */
export interface Target {
  kind: "display" | "screen";
  id: string;
}

interface Carried {
  id: string;
  title: string;
  x: number;
  y: number;
}

/** For what a screen can be let go on. */
export const target = (kind: Target["kind"], id: string) => ({ "data-target": `${kind} ${id}` });

function targetAt(x: number, y: number): Target | undefined {
  const found = document.elementFromPoint(x, y)?.closest<HTMLElement>("[data-target]")?.dataset.target;
  const [kind, id] = found?.split(" ") ?? [];
  return kind && id ? { kind: kind as Target["kind"], id } : undefined;
}

/** A screen that is taken along with the pointer. Escape puts it back. `can`: whether something happens there. */
export function useCarry(can: (id: string, to: Target) => boolean, drop: (id: string, to: Target) => void) {
  const [carried, setCarried] = useState<Carried>();
  const [over, setOver] = useState<Target>();
  /** It was just let go: the browser takes that for a press too. */
  const was = useRef(false);
  const end = useRef<(() => void) | undefined>(undefined);
  const now = useRef({ can, drop });
  now.current = { can, drop };
  useEffect(() => () => end.current?.(), []);

  const begin = (event: PointerEvent<HTMLElement>, id: string, title: string) => {
    was.current = false;
    if (event.button !== 0) return;
    const { clientX, clientY, pointerId, currentTarget: by } = event;
    const scrolled = by.closest("main");
    const stop = new AbortController();
    const { signal } = stop;
    let at = { x: clientX, y: clientY };
    let to: Target | undefined;
    let isGoing = false;
    let frame = 0;
    const look = () => {
      const found = targetAt(at.x, at.y);
      const next = found && now.current.can(id, found) ? found : undefined;
      if (next?.kind === to?.kind && next?.id === to?.id) return;
      to = next;
      setOver(next);
    };
    const scroll = () => {
      frame = requestAnimationFrame(scroll);
      const box = scrolled?.getBoundingClientRect();
      const by = !box ? 0 : at.y < box.top + NEAR ? -STEP : at.y > box.bottom - NEAR ? STEP : 0;
      if (by === 0) return;
      scrolled?.scrollBy(0, by);
      look();
    };
    const finish = (isDropped: boolean) => {
      stop.abort();
      cancelAnimationFrame(frame);
      end.current = undefined;
      setCarried(undefined);
      setOver(undefined);
      was.current = isGoing;
      if (isDropped && isGoing && to) now.current.drop(id, to);
    };
    end.current = () => finish(false);
    window.addEventListener(
      "pointermove",
      (move) => {
        at = { x: move.clientX, y: move.clientY };
        if (!isGoing && Math.hypot(at.x - clientX, at.y - clientY) < STILL) return;
        if (!isGoing) {
          isGoing = true;
          by.setPointerCapture(pointerId);
          scroll();
        }
        setCarried({ id, title, ...at });
        look();
      },
      { signal },
    );
    window.addEventListener("pointerup", () => finish(true), { signal });
    window.addEventListener("pointercancel", () => finish(false), { signal });
    window.addEventListener("blur", () => finish(false), { signal });
    window.addEventListener(
      "keydown",
      (key) => {
        if (key.key !== "Escape" || !isGoing) return;
        key.preventDefault();
        finish(false);
      },
      { signal, capture: true },
    );
  };
  return {
    begin,
    over,
    carried,
    /** Whether that press was the end of carrying it. Asked once: the next one is a press again. */
    wasCarried: () => {
      const is = was.current;
      was.current = false;
      return is;
    },
  };
}

export function Ghost({ carried, words }: { carried: Carried; words: string }) {
  return (
    <div className={styles.ghost} aria-hidden="true" style={{ translate: `${carried.x + 14}px ${carried.y + 12}px` }}>
      {words}
    </div>
  );
}

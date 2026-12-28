// What the display says of its page: that the rules wait after a touch, and that it is locked. A hold there ends either. Everything else a
// finger does there is for what lies under it.
import { type CSSProperties, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { Holds } from "../../engine/actions/fingers.ts";
import { freeInside, place, type Size } from "../../engine/grid/place.ts";
import type { WireLivePage, WireOwnScreen } from "../../formats/types.ts";
import { send } from "../server.ts";
import "./marks.css";

/** Whether there are rules that could change its page. */
const hasRules = ({ display, screen }: WireOwnScreen) =>
  display.rules !== false && display.page === undefined && screen?.rules?.some(({ off }) => off !== true) === true;

const PATHS = {
  waits: "M12 7v5l3 2M21 12a9 9 0 1 1-18 0a9 9 0 0 1 18 0",
  locked: "M6 11h12v9H6zM8.5 11V7.5a3.5 3.5 0 0 1 7 0V11",
};
type What = keyof typeof PATHS;

/** So many ms longer than a hold is on this display. */
const SURE = 400;
/** How long it says how, in ms. */
const SAYS = 6000;
/** So long nobody has to have touched the display before it says that the rules wait, in ms. */
const QUIET = 2000;
/** So far beside it a finger still means it, in px. */
const NEAR = 16;
/** How high it is when it is small, and the least it can be to be read, in px. */
const [HIGH, LEAST] = [20, 16];
/** So far it keeps off the edge when the rim has more room than it needs, in px: it stays in the corner. */
const OFF = 4;

/** Whether nobody has touched the display for a while. */
function useQuiet(): boolean {
  const [isQuiet, setQuiet] = useState(true);
  useEffect(() => {
    let timer: ReturnType<typeof setTimeout> | undefined;
    const stop = new AbortController();
    const listening = { capture: true, passive: true, signal: stop.signal };
    const down = () => {
      clearTimeout(timer);
      setQuiet(false);
    };
    const up = () => {
      clearTimeout(timer);
      timer = setTimeout(() => setQuiet(true), QUIET);
    };
    // After the page has heard of it: by then a finger that holds the mark itself keeps it there.
    addEventListener("pointerdown", down, { passive: true, signal: stop.signal });
    for (const name of ["pointerup", "pointercancel"]) addEventListener(name, up, listening);
    return () => {
      stop.abort();
      clearTimeout(timer);
    };
  }, []);
  return isQuiet;
}

function useSize(): Size {
  const [size, setSize] = useState({ width: innerWidth, height: innerHeight });
  useEffect(() => {
    const changed = () => setSize({ width: innerWidth, height: innerHeight });
    addEventListener("resize", changed);
    return () => removeEventListener("resize", changed);
  }, []);
  return size;
}

/** How much room the page leaves under all it shows, in px. */
function useRim({ screen, display, widgets }: WireOwnScreen, id: string | null | undefined): number {
  const size = useSize();
  return useMemo(() => {
    const page = screen?.pages.find((one) => one.id === id) ?? screen?.pages[0];
    if (!screen || !page) return 0;
    try {
      const boxes = place(screen, page, size, { display, widgets }).map(({ box }) => box);
      return freeInside(boxes, size).bottom;
    } catch {
      // One that can't be drawn says so in its own place, and the display isn't blank for the sake of a mark.
      return 0;
    }
  }, [screen, display, widgets, id, size]);
}

interface Said {
  /** What it said in words already. */
  said: Set<What>;
  what: What;
  words: string;
  /** What is left of them when it is small. */
  small?: string;
  rim: number;
  lasts: number;
  holds: Holds;
  isSeen: boolean;
  done: () => void;
}

function Mark({ said, what, words, small, rim, lasts, holds, isSeen, done }: Said) {
  const node = useRef<HTMLButtonElement>(null);
  const [isSmall, setSmall] = useState(said.has(what));
  const [isHeld, setHeld] = useState(false);
  const isThere = isSeen || isHeld;
  useEffect(() => {
    if (!isThere || said.has(what)) return;
    const timer = setTimeout(() => {
      said.add(what);
      setSmall(true);
    }, SAYS);
    return () => clearTimeout(timer);
  }, [isThere, said, what]);
  useLayoutEffect(() => {
    if (!isThere) return;
    holds.at = ({ x, y }) => {
      const box = node.current?.getBoundingClientRect();
      if (!box || x < box.left - NEAR || x > box.right + NEAR || y < box.top - NEAR || y > box.bottom + NEAR)
        return undefined;
      const leave = () => setHeld(false);
      const run = () => {
        leave();
        done();
      };
      return { lasts, begin: () => setHeld(true), leave, run };
    };
    return () => {
      holds.at = undefined;
    };
  });
  if (!isThere) return null;
  const isShort = isSmall && !isHeld;
  // In the rim of the page where that has room for it, or else at the edge, over what is there.
  const high = rim >= LEAST ? Math.min(rim, HIGH) : HIGH;
  const below = isShort && rim >= LEAST ? Math.min((rim - high) / 2, OFF) : 2;
  const style = { "--high": `${high}px`, "--below": `${below}px`, "--lasts": `${lasts}ms` } as CSSProperties;
  return (
    // No finger gets to it. It can be pressed with the keyboard, and by a screen reader.
    <button
      type="button"
      className="mark"
      ref={node}
      data-small={isShort ? "" : undefined}
      data-held={isHeld ? "" : undefined}
      style={style}
      aria-label={words}
      onClick={done}
    >
      <svg viewBox="0 0 24 24" aria-hidden="true">
        <path d={PATHS[what]} />
      </svg>
      {isShort ? small : words}
    </button>
  );
}

const unlock = () => void send("/api/do", { do: "screen.lock", with: { on: false } }).catch(() => {});
const endWait = () => void send("/api/touch", { end: true }).catch(() => {});

export function Marks({
  page,
  own,
  hold,
  holds,
}: {
  page: WireLivePage;
  own: WireOwnScreen;
  hold: number;
  holds: Holds;
}) {
  const [said] = useState(() => new Set<What>());
  const isQuiet = useQuiet();
  const given = { said, holds, rim: useRim(own, page.page), lasts: hold + SURE };
  if (page.locked)
    return <Mark key="locked" {...given} what="locked" words="Locked. Hold to unlock" isSeen={true} done={unlock} />;
  if (!page.waits || !hasRules(own)) return null;
  const hour12 = own.units.clock === "12";
  const at = new Date(page.waits).toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit", hour12 });
  const words = `Rules paused until ${at}. Hold to resume`;
  return <Mark key="waits" {...given} what="waits" words={words} small={at} isSeen={isQuiet} done={endWait} />;
}

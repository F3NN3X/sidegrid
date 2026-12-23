// What a rule says on the island, on one line beside the time. When there is no room for both it stands alone, and may take two. A number
// in it that gets longer and shorter moves nothing: it is wider at once, and narrower only after a while.
import { useEffect, useLayoutEffect, useReducer, useRef } from "react";
import { mark } from "../../write";

/** Milliseconds a text has to be shorter until its room is. */
const SHRINKS = 4000;

interface Room {
  width: number;
  isAlone: boolean;
}
/** The room it had, and what it was for. */
interface Held extends Room {
  of: string;
}

function put(words: HTMLElement, inside: Element, { width, isAlone }: Partial<Room>) {
  words.style.minWidth = width === undefined ? "" : `${width}px`;
  mark(inside, "data-alone", isAlone ? "" : undefined);
  mark(words, "data-one", isAlone ? undefined : "");
}

/** The room it takes by itself. */
function roomOf(words: HTMLElement, inside: Element): Room {
  put(words, inside, {});
  const isAlone = words.scrollWidth > words.clientWidth + 1;
  put(words, inside, { isAlone });
  return { width: Number.parseFloat(getComputedStyle(words).width), isAlone };
}
const isLess = (now: Room, held: Room) => (now.isAlone === held.isAlone ? now.width < held.width : held.isAlone);

interface Given {
  children: string;
  /** What it says, whatever the numbers in it are. */
  what: string;
  /** All that decides how much room there is, and how wide its letters are. */
  room: string;
  isSide: boolean;
}

export function Said({ children, what, room, isSide }: Given) {
  const node = useRef<HTMLSpanElement>(null);
  const held = useRef<Held>(undefined);
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const [turn, again] = useReducer((count: number) => count + 1, 0);
  // Digits are all as wide as another, so a timer is measured once.
  const long = children.replace(/\d/g, "0");
  const of = `${what} ${room}`;
  // biome-ignore lint/correctness/useExhaustiveDependencies: what is measured is what it says, in which room and in which letters.
  useLayoutEffect(() => {
    const words = node.current;
    const inside = words?.closest(".in");
    if (!words || !inside || isSide) return;
    const [now, last] = [roomOf(words, inside), held.current];
    if (last?.of === of && isLess(now, last)) {
      put(words, inside, last);
      timer.current ??= setTimeout(() => {
        [timer.current, held.current] = [undefined, undefined];
        again();
      }, SHRINKS);
      return;
    }
    clearTimeout(timer.current);
    timer.current = undefined;
    held.current = { ...now, of };
    put(words, inside, now);
  }, [long, of, isSide, turn]);
  // The sheet of another theme is put on after this was drawn, and a font can come later still.
  // biome-ignore lint/correctness/useExhaustiveDependencies: for each other room and theme.
  useEffect(() => {
    const anew = () => {
      held.current = undefined;
      again();
    };
    anew();
    document.fonts.addEventListener("loadingdone", anew);
    return () => document.fonts.removeEventListener("loadingdone", anew);
  }, [room]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: on a side nothing of it is measured.
  useLayoutEffect(() => {
    const words = node.current;
    const inside = words?.closest(".in");
    return () => {
      clearTimeout(timer.current);
      [timer.current, held.current] = [undefined, undefined];
      if (inside) mark(inside, "data-alone", undefined);
      if (words) {
        words.style.minWidth = "";
        mark(words, "data-one", undefined);
      }
    };
  }, [isSide]);
  return (
    <span className="says" dir="auto" ref={node}>
      {children}
    </span>
  );
}

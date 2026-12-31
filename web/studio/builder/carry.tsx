// A part that goes with the pointer: over one of the sizes or over the list, a line shows where it would go.
import { type PointerEvent, useEffect, useState } from "react";
import type { Widget } from "../../formats/types.ts";
import { follow, giveUp } from "../frame/follow.ts";
import { type Goal, inWords, isBox, listAt, type Side, whyNot } from "../pick/part/move.ts";
import { lineOf, nameOf, partAt } from "../pick/part/parts.ts";
import { placeNow } from "../pick/part/still.ts";
import pointer from "../pick/value/carried.module.css";
import { isSeen, under } from "./canvas.tsx";
import styles from "./list.module.css";

type Box = Pick<DOMRect, "left" | "top" | "width" | "height">;
interface Landing {
  goal: Goal;
  /** The line, or all round what it goes into, in the window. */
  line: Box;
}

/** So near to the edge of a row or a column it goes beside that, and not into it, in px. */
const EDGE = 7;
const THICK = 3;

function lineAt({ left, top, width, height }: Box, side: Side): Box {
  if (side === "in") return { left, top, width, height };
  const isUpright = side === "left" || side === "right";
  const [x, y] = [side === "right" ? left + width : left, side === "below" ? top + height : top];
  return isUpright
    ? { left: x - THICK / 2, top, width: THICK, height }
    : { left, top: y - THICK / 2, width, height: THICK };
}

/** Which side of it is the nearest, and how near in px. */
function nearest({ left, top, width, height }: Box, x: number, y: number): [side: Side, px: number][] {
  const all: [Side, number][] = [
    ["left", x - left],
    ["right", left + width - x],
    ["above", y - top],
    ["below", top + height - y],
  ];
  return all.sort(([, a], [, b]) => a - b);
}

/** Over a widget as it is drawn. */
function inFrame(frame: Element, widget: Widget, own: string, x: number, y: number): Landing | undefined {
  const isOther = (node: HTMLElement) => {
    const at = node.dataset.at ?? "";
    return at !== own && !at.startsWith(`${own}/`) && partAt(widget, at) !== undefined;
  };
  const node = under(frame, x, y, isOther);
  const at = node?.dataset.at;
  if (!node || at === undefined) return undefined;
  const land = (at: string, side: Side, by: Element): Landing => ({
    goal: { at, side },
    line: lineAt(by.getBoundingClientRect(), side),
  });
  // The outermost first: at its very edge it goes beside all of it.
  for (const { at: outer, spec } of lineOf(widget, at)) {
    const box = isBox(spec) && listAt(outer) && node.closest(`[data-at="${CSS.escape(outer)}"]`);
    if (!box) continue;
    const [[side, px]] = nearest(box.getBoundingClientRect(), x, y) as [[Side, number]];
    if (px < EDGE) return land(outer, side, box);
  }
  const { spec } = partAt(widget, at) ?? {};
  if (spec && isBox(spec)) {
    const isRow = "row" in spec;
    const inside = [...node.querySelectorAll<HTMLElement>(`[data-at^="${CSS.escape(`${at}/`)}"]`)].filter(
      (one) => listAt(one.dataset.at ?? "")?.box === at && isOther(one) && isSeen(one),
    );
    const middle = (one: Element) => {
      const { left, top, width, height } = one.getBoundingClientRect();
      return isRow ? left + width / 2 : top + height / 2;
    };
    const next = inside.find((one) => middle(one) > (isRow ? x : y));
    if (next) return land(next.dataset.at as string, isRow ? "left" : "above", next);
    const last = inside.at(-1);
    return last ? land(last.dataset.at as string, isRow ? "right" : "below", last) : land(at, "in", node);
  }
  const box = node.getBoundingClientRect();
  const way = listAt(at)?.way;
  const share = ([side, px]: [Side, number]) => {
    const isAcross = side === "left" || side === "right";
    // The way its row or column lies is easier to hit: the other way makes a new one.
    return (px / (isAcross ? box.width : box.height)) * (way === (isAcross ? "row" : "col") || !way ? 1 : 1.7);
  };
  const [side] = nearest(box, x, y).toSorted((a, b) => share(a) - share(b))[0] as [Side, number];
  return land(at, side, node);
}

/** Over the list of parts: at the upper or lower rim of a line beside it, and in the middle of a row or a column into it. */
function inList(line: HTMLElement, widget: Widget, y: number): Landing | undefined {
  const { line: at = "" } = line.dataset;
  const { spec } = partAt(widget, at) ?? {};
  if (!spec) return undefined;
  const box = line.getBoundingClientRect();
  const from = (y - box.top) / box.height;
  const rim = isBox(spec) ? 0.3 : 0.5;
  const isWhole = isBox(spec) && !listAt(at);
  const side = isWhole || (from >= rim && from <= 1 - rim) ? "in" : from < rim ? "before" : "after";
  return { goal: { at, side }, line: lineAt(box, side === "before" ? "above" : side === "after" ? "below" : "in") };
}

function landing(widget: Widget, own: string, x: number, y: number): Landing | undefined {
  const over = document.elementFromPoint(x, y);
  const frame = over?.closest("[data-size-of]");
  if (frame) return inFrame(frame, widget, own, x, y);
  const line = over?.closest<HTMLElement>("[data-line]");
  return line ? inList(line, widget, y) : undefined;
}

interface Shown {
  x: number;
  y: number;
  words: string;
  line?: Box;
  isIn?: boolean;
}
let show: (now: Shown | undefined) => void = () => {};

/** What goes with the pointer, and the line. */
export function Carried() {
  const [now, setNow] = useState<Shown>();
  useEffect(() => {
    show = setNow;
    return () => {
      show = () => {};
    };
  }, []);
  if (!now) return null;
  return (
    <>
      {now.line && <div className={now.isIn ? `${styles.lands} ${styles.into}` : styles.lands} style={now.line} />}
      <p className={pointer.carried} style={{ translate: `${now.x + 14}px ${now.y + 12}px` }}>
        {now.words}
      </p>
    </>
  );
}

interface Carry {
  /** The widget as it is drawn. */
  now: () => Widget;
  onBegin: (at: string) => void;
  onDrop: (at: string, goal: Goal) => void;
  /** It was only pressed. */
  onStill?: () => void;
}

/** So near to the rim of the list it goes on, in px, and so far each time. */
const [RIM, FAR] = [28, 14];

/** Takes a part along with the pointer until it is let go. */
export function carry(event: PointerEvent, from: string, { now, onBegin, onDrop, onStill }: Carry) {
  let [seen, at] = [now(), from];
  let goal: Goal | undefined;
  follow(event.nativeEvent, {
    cursor: "grabbing",
    onStill,
    onBegin: () => onBegin(at),
    onMove({ clientX: x, clientY: y }) {
      const widget = now();
      const place = placeNow(seen, at, widget);
      // Somebody else can have taken it away meanwhile.
      if (place === undefined) return giveUp();
      [seen, at] = [widget, place];
      const tree = document.elementFromPoint(x, y)?.closest('[role="tree"]');
      if (tree) {
        const { top, bottom } = tree.getBoundingClientRect();
        tree.scrollBy(0, y < top + RIM ? -FAR : y > bottom - RIM ? FAR : 0);
      }
      const found = landing(widget, at, x, y);
      const why = found && whyNot(widget, at, found.goal);
      goal = why ? undefined : found?.goal;
      const words = why ?? (goal ? inWords(widget, goal) : nameOf(partAt(widget, at)?.spec ?? {}));
      show({ x, y, words, ...(goal && { line: found?.line, isIn: goal.side === "in" }) });
    },
    onEnd(isDone) {
      show(undefined);
      if (isDone && goal) onDrop(at, goal);
    },
  });
}

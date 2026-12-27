// For finding out what is wrong with a touchscreen: dots where fingers are, a strip with how the last touch was read, and what touches led
// to. A tap with three fingers shows the strip, and hides it, unless the display has something else for that.
import { useEffect, useRef, useState, useSyncExternalStore } from "react";
import { headingOf, type Read, Strokes, speedOf, type Tuning } from "../../engine/actions/strokes.ts";
import { howIs } from "../../engine/actions/touchscreen.ts";
import type { WirePanel } from "../../formats/types.ts";
import type { Did } from "./did.ts";
import "./fault.css";

/** Milliseconds a dot stays after its finger. */
const STAYS = 400;

const px = (value: number) => `${Math.round(value)} px`;
/** What the touch was, and by how much. */
function wordsOf({ is, strokes }: Read, { slop, hold }: Tuning): string {
  const [first] = strokes;
  const fingers = strokes.length > 1 ? ` with ${strokes.length} fingers` : "";
  const [x, y] = [first.to.x - first.from.x, first.to.y - first.from.y];
  const far = px(Math.hypot(x, y));
  if (is === "tap") return `Tap${fingers} at ${Math.round(first.from.x)}, ${Math.round(first.from.y)}, moved ${far}`;
  if (is === "hold") return `Hold${fingers}, ${Math.round(first.ms)} ms (from ${hold} ms)`;
  const way = headingOf(first) ?? (y < 0 ? "up" : "down");
  const how = `${far} in ${Math.round(first.ms)} ms, ${Math.round(speedOf(first))} px a second`;
  return is === "swipe" ? `Swipe ${way}${fingers}, ${how}` : `No tap (over ${slop} px) and no swipe${fingers}: ${how}`;
}

interface Props {
  tuning: Tuning;
  show: readonly string[];
  did: Did;
  isLinked: boolean;
  /** A tap with three fingers does something else here. */
  isTapTaken: boolean;
  /** Of a touchscreen that Sidegrid reads itself. */
  panel?: WirePanel;
}

export function Fault({ tuning, show, did, isLinked, isTapTaken, panel }: Props) {
  const dots = useRef<HTMLDivElement>(null);
  const [said, setSaid] = useState("Nothing was touched yet");
  /** Three fingers turned it to the other way than it is set to. */
  const [isTurned, setTurned] = useState(false);
  const [hasDots, hasStrip] = [show.includes("dots"), show.includes("strip") !== (isTurned && !isTapTaken)];
  const lines = useSyncExternalStore(did.hear, () => did.lines);
  const now = useRef({ tuning, hasDots, isTapTaken });
  useEffect(() => {
    now.current = { tuning, hasDots, isTapTaken };
  });
  useEffect(() => {
    const [strokes, all] = [new Strokes(), new Map<number, HTMLElement>()];
    const stop = new AbortController();
    const listening = { capture: true, passive: true, signal: stop.signal };
    const put = (dot: HTMLElement | undefined, { clientX, clientY }: PointerEvent) =>
      dot?.style.setProperty("translate", `${clientX}px ${clientY}px`);
    // Ours says where a finger will be by the time it is drawn. A browser's own would leave the dot there.
    const drawn = (event: PointerEvent) => (event.isTrusted ? event : (event.getPredictedEvents?.()[0] ?? event));
    /** How much later than the fastest one the page heard of the first finger, in words. Only of one of ours, which says when it was. */
    let late = "";
    const down = (event: PointerEvent) => {
      if (event.isPrimary)
        late = event.isTrusted ? "" : `, ${Math.max(Math.round(performance.now() - event.timeStamp), 0)} ms late`;
      const { tuning, hasDots } = now.current;
      strokes.down(event.pointerId, { x: event.clientX, y: event.clientY }, event.timeStamp, tuning, event.isPrimary);
      if (!hasDots) return;
      const dot = document.createElement("i");
      put(dot, event);
      dots.current?.append(dot);
      all.set(event.pointerId, dot);
    };
    const leave = ({ pointerId }: PointerEvent) => {
      const dot = all.get(pointerId);
      all.delete(pointerId);
      dot?.toggleAttribute("data-gone", true);
      if (dot) setTimeout(() => dot.remove(), STAYS);
    };
    const up = (event: PointerEvent) => {
      leave(event);
      const { tuning, isTapTaken } = now.current;
      const read = strokes.up(
        event.pointerId,
        { x: event.clientX, y: event.clientY },
        event.timeStamp,
        tuning,
        innerWidth,
      );
      if (!read) return;
      setSaid(wordsOf(read, tuning) + late);
      if (read.is === "tap" && read.strokes.length === 3 && !isTapTaken) setTurned((was) => !was);
    };
    const lost = (event: PointerEvent) => {
      leave(event);
      strokes.lose(event.pointerId);
      setSaid("The browser took the touch, such as for a list that scrolls");
    };
    addEventListener("pointerdown", down, listening);
    addEventListener("pointermove", (event) => put(all.get(event.pointerId), drawn(event)), listening);
    addEventListener("pointerup", up, listening);
    addEventListener("pointercancel", lost, listening);
    return () => {
      stop.abort();
      for (const dot of all.values()) dot.remove();
    };
  }, []);
  const hasActions = show.includes("actions");
  return (
    <div className="fault" aria-hidden="true">
      <div ref={dots} />
      {(hasStrip || hasActions) && (
        <div className="strip">
          {hasActions && <p>{lines.join("\n") || "No touch did anything yet"}</p>}
          {hasStrip && (
            <p>
              {isLinked ? "Connected" : "Not connected"} · {panel?.state && `${howIs(panel)} · `}
              {innerWidth} × {innerHeight} · {said}
            </p>
          )}
        </div>
      )}
    </div>
  );
}

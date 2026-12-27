import { type RefObject, useEffect, useLayoutEffect, useRef } from "react";
import { follow } from "../pick/value/readings.ts";
import { type Reading, stepsOf } from "../pick/value/steps.ts";
import type { Line } from "./lines.ts";
import { REST } from "./window.ts";

const MINUTE = 60_000;
const SVG = "http://www.w3.org/2000/svg";
const BOX = [
  ["viewBox", "0 0 100 100"],
  ["preserveAspectRatio", "none"],
  ["aria-hidden", "true"],
] as const;
/** Milliseconds between two drawings. Over Remote Desktop each of them is sent. */
const EVERY = 2000;

/** The path in a cell. It is made the first time: a row that only goes by costs nothing for it. */
function pathIn(cell: Element): SVGPathElement {
  const there = cell.querySelector("path");
  if (there) return there;
  const [svg, path] = [document.createElementNS(SVG, "svg"), document.createElementNS(SVG, "path")];
  for (const [name, value] of BOX) svg.setAttribute(name, value);
  svg.append(path);
  cell.append(svg);
  return path;
}

/** One that is drawn: what was read of it, and how that ends. */
interface Trace {
  readings: { current: Reading[] };
  stop: () => void;
}

/**
 * Draws the last minute of the numbers that are seen, each as one line, into the cell that has its id as `data-trace`. While the list is
 * scrolled nothing is drawn and nothing is asked for. With another `cleared` all of them begin again.
 */
export function useTraces(
  list: RefObject<HTMLElement | null>,
  lines: readonly Line[],
  height: number,
  cleared: number,
) {
  const now = useRef(lines);
  const soon = useRef(() => {});
  useLayoutEffect(() => {
    now.current = lines;
  });
  const isThere = lines.length > 0;
  // biome-ignore lint/correctness/useExhaustiveDependencies: what was read before is forgotten for each.
  useEffect(() => {
    const own = isThere ? list.current : null;
    if (!own) return;
    const traces = new Map<string, Trace>();
    /** What was seen of those that went out of sight, for when they come back. */
    const left = new Map<string, Reading[]>();
    let timer: ReturnType<typeof setTimeout>;
    const draw = () => {
      const { scrollTop, clientHeight } = own;
      const seen = now.current.slice(Math.floor(scrollTop / height), Math.ceil((scrollTop + clientHeight) / height));
      const wanted = new Map(seen.flatMap((one) => (one.is === "value" && isDrawn(one.value) ? [[one.id, one]] : [])));
      const until = Date.now();
      for (const [id, { stop, readings }] of traces) {
        if (wanted.has(id)) continue;
        stop();
        traces.delete(id);
        // Nobody listens from here on.
        left.set(id, [...readings.current, { at: until, value: null }]);
      }
      for (const [id, readings] of left) if ((readings.at(-1)?.at ?? 0) < until - MINUTE) left.delete(id);
      for (const [id, { value }] of wanted) {
        if (traces.has(id)) continue;
        const readings: Trace["readings"] = { current: [] };
        traces.set(id, { readings, stop: follow(readings, id, value.history, 1, () => at(EVERY / 10)) });
        // The server keeps more of those that have a history.
        if (!value.history) readings.current = [...(left.get(id) ?? []), ...readings.current];
        left.delete(id);
      }
      for (const cell of own.querySelectorAll<HTMLElement>("[data-trace]")) {
        const readings = traces.get(cell.dataset.trace ?? "")?.readings.current;
        // One that went out of sight has none until it is back: it would end where it was left.
        if (!readings) {
          cell.replaceChildren();
          continue;
        }
        const drawn = stepsOf(readings, until - MINUTE, until).path;
        const path = pathIn(cell);
        if (path.getAttribute("d") !== drawn) path.setAttribute("d", drawn);
      }
      at(EVERY);
    };
    /** When it is drawn next. A sooner time stays. */
    let next = 0;
    const at = (wait: number, isNew = false) => {
      const then = performance.now() + wait;
      if (!isNew && next > performance.now() && next < then) return;
      next = then;
      clearTimeout(timer);
      timer = setTimeout(() => {
        next = 0;
        draw();
      }, wait);
    };
    /** Each move of the list puts it off. */
    const rest = () => at(REST, true);
    soon.current = rest;
    rest();
    own.addEventListener("scroll", rest, { passive: true });
    return () => {
      soon.current = () => {};
      clearTimeout(timer);
      own.removeEventListener("scroll", rest);
      for (const { stop } of traces.values()) stop();
    };
  }, [list, isThere, height, cleared]);
  // Others are seen after it was searched or folded.
  // biome-ignore lint/correctness/useExhaustiveDependencies: for each of them.
  useEffect(() => soon.current(), [lines]);
}

/** Whether a line says anything of it. */
export const isDrawn = ({ type }: { type: string }) => type === "number";

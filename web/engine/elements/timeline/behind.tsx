// What a timeline has behind its blocks: another list with times, as a faint line with bars under it.
import { useMemo } from "react";
import type { Timeline } from "../../../formats/types";
import type { Scope } from "../../scope";
import { within } from "../../values/names";
import type { Look } from "../../values/readers";
import type { Reading } from "../../values/reading";
import { mark, say } from "../../write";

/** Of the depth it is drawn in: where the lowest and the highest of the line are, and how high a bar of 100 % is. */
const [LOW, HIGH, BAR] = [18, 78, 45];
/** Px that a number has along the time at least. */
const [ACROSS, DOWN] = [46, 30];
const LONGEST = 6 * 3_600_000;

type Given = NonNullable<Timeline["behind"]>;
interface Point {
  at: number;
  line?: number;
  /** The number of the line, as it is written. */
  said: string;
  bar?: number;
}
const numberOr = (value: unknown) => (typeof value === "number" && Number.isFinite(value) ? value : undefined);

function pointsOf(list: unknown, { at, line, bars }: Given, said: Reading[]): Point[] {
  const field = (item: unknown, name: string | undefined) =>
    name === undefined ? undefined : numberOr(within(item, name.split("."), "id"));
  const all = Array.isArray(list) ? list : [];
  return all
    .flatMap((item, i) => {
      const time = field(item, at);
      if (time === undefined) return [];
      const { text = "", unit = "" } = said[i] ?? {};
      // Of a temperature the sign says enough.
      const words = `${text}${unit.startsWith("°") ? "°" : ""}`;
      return [{ at: time, line: field(item, line), said: words, bar: field(item, bars) }];
    })
    .sort((a, b) => a.at - b.at);
}

/** Where a moment is, in per cent of what is seen. */
type Along = (at: number) => number;

/** The line, and the area under it. What nobody knows, and hours that are missing, are a gap. */
function lines(points: Point[], along: Along, isUpright: boolean) {
  const known = points.flatMap(({ line }) => line ?? []);
  const [least, most] = [Math.min(...known), Math.max(...known)];
  const deep = (value: number) => (most > least ? LOW + ((value - least) / (most - least)) * (HIGH - LOW) : 50);
  const put = (x: number, y: number) =>
    isUpright ? `${y.toFixed(2)} ${x.toFixed(2)}` : `${x.toFixed(2)} ${(100 - y).toFixed(2)}`;
  const runs: Point[][] = [];
  let last: Point | undefined;
  for (const point of points) {
    const isNext = last?.line !== undefined && point.at - last.at <= LONGEST;
    if (point.line !== undefined) {
      if (isNext) runs.at(-1)?.push(point);
      else runs.push([point]);
    }
    last = point;
  }
  const line = runs.map((run) => `M${run.map((one) => put(along(one.at), deep(one.line ?? 0))).join("L")}`);
  const area = runs.map((run, i) => {
    const [from, to] = [along(run[0].at), along((run.at(-1) as Point).at)];
    return `${line[i]}L${put(to, 0)}L${put(from, 0)}Z`;
  });
  const bars = points.map(({ at, bar }, i) => {
    const step = (points[i + 1]?.at ?? at) - at || at - (points[i - 1]?.at ?? at);
    if (!bar || step <= 0) return "";
    const [from, to, high] = [along(at), along(at + step * 0.86), (Math.min(bar, 100) / 100) * BAR];
    return `M${put(from, 0)}L${put(from, high)}L${put(to, high)}L${put(to, 0)}Z`;
  });
  return { line: line.join(""), area: area.join(""), bars: bars.join("") };
}

/** From when to when something lies over it. */
export type Taken = readonly { from: number; to: number }[];

/** Of those that are seen, as many as there is room for, each with its number. None is under a block, where neither could be read. */
function words(node: HTMLElement, points: Point[], along: Along, taken: Taken, isUpright: boolean) {
  const [size, room] = isUpright ? [node.clientHeight, DOWN] : [node.clientWidth, ACROSS];
  const edge = size > 0 ? (room / 2 / size) * 100 : 50;
  const all: { place: number; text: string }[] = [];
  for (const { at, line, said } of points) {
    const place = along(at);
    const isFree = place - (all.at(-1)?.place ?? Number.NEGATIVE_INFINITY) >= edge * 2;
    const isUnder = taken.some(({ from, to }) => along(from) < place + edge && along(to) > place - edge);
    if (line === undefined || place < edge || place > 100 - edge || !isFree || isUnder) continue;
    all.push({ place, text: said });
  }
  while (node.children.length > all.length) node.lastElementChild?.remove();
  while (node.children.length < all.length) node.append(document.createElement("span"));
  all.forEach(({ place, text }, i) => {
    const label = node.children[i] as HTMLElement;
    label.style.setProperty(isUpright ? "top" : "left", `${place.toFixed(2)}%`);
    say(label, text);
  });
}

type Span = (look: Look) => readonly [from: number, to: number];

interface Props {
  given: Given;
  span: Span;
  /** The blocks, and now. */
  taken: (look: Look) => Taken;
  scope: Scope;
  isUpright: boolean;
}

export function Behind({ given, span, taken, scope, isUpright }: Props) {
  const ref = useMemo(() => {
    let redraw = () => {};
    const observer = new ResizeObserver(() => redraw());
    const write = scope.write((node: HTMLDivElement) => {
      const [read, readSaid] = [scope.raw(given.list), scope.field(given.list, given.line)];
      const shows = given.if === undefined ? () => true : scope.condition(given.if);
      const [area, bars, line] = node.querySelectorAll("path");
      const numbers = node.querySelector(".numbers") as HTMLElement;
      observer.observe(node);
      let again: Look | undefined;
      const draw = (look: Look) => {
        again = look;
        const points = shows(look) ? pointsOf(read(look).value, given, readSaid(look)) : [];
        const [from, to] = span(look);
        const along: Along = (at) => ((at - from) / (to - from)) * 100;
        const drawn = lines(points, along, isUpright);
        mark(area, "d", drawn.area);
        mark(bars, "d", drawn.bars);
        mark(line, "d", drawn.line);
        words(numbers, points, along, taken(look), isUpright);
      };
      redraw = () => again && draw(again);
      return draw;
    });
    return (node: HTMLDivElement | null) => {
      const stop = write(node);
      return () => {
        stop?.();
        observer.disconnect();
      };
    };
  }, [given, span, taken, scope, isUpright]);
  return (
    <div className="outlook" aria-hidden="true" ref={ref}>
      <svg viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true">
        <path className="area" />
        <path className="rain" />
        <path className="line" />
      </svg>
      <div className="numbers" data-part="label" />
    </div>
  );
}

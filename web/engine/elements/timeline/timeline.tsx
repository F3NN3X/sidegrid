import { memo, useMemo } from "react";
import type { Timeline } from "../../../formats/types";
import { Element } from "../../element";
import type { Scope } from "../../scope";
import { format, UNKNOWN } from "../../values/format";
import { within } from "../../values/names";
import type { Look } from "../../values/readers";
import { named, type Rows } from "../../values/rows";
import { mark, say } from "../../write";
import { common } from "../common";
import { useListed } from "../list/list";
import { Line } from "../text/text";

const HOUR = 3_600_000;
/** Hours between the times that are written, and the px between two of those. */
const [EVERY, BETWEEN] = [[1, 2, 3, 4, 6, 12, 24], 10];

/** Where what is seen begins and ends: today, or so many hours before and after now. */
function spanOf({ span = [-1, 8] }: Timeline, now: number): [from: number, to: number] {
  if (span === "day") {
    const from = new Date(now).setHours(0, 0, 0, 0);
    // Not always 24 hours: twice a year the clock is changed.
    return [from, new Date(from).setHours(24, 0, 0, 0)];
  }
  const [from = -1, to = 8] = span;
  return [now + from * HOUR, now + Math.max(to, from + 1) * HOUR];
}

interface Placed {
  from: number;
  to: number;
  lane: number;
}

/**
 * The lane of everything that is seen, by the name its row has. Those that overlap get one each; with a field that names the lane,
 * those of one name stay together.
 */
function lanesOf(list: unknown[], spec: Timeline, keyOf: string, [from, to]: [number, number], now: number) {
  const time = (item: unknown, field: string) => {
    const at = within(item, field.split("."), "id");
    return typeof at === "number" && Number.isFinite(at) ? at : undefined;
  };
  const seen = named(list, keyOf).flatMap(({ key, item }) => {
    const start = time(item, spec.at);
    // Without an end it lasts until now.
    const end = time(item, spec.to) ?? Math.max(now, start ?? now);
    if (start === undefined || start >= to || end <= from) return [];
    const group = spec.lane ? String(within(item, spec.lane.split("."), "id") ?? "") : "";
    return [{ key, start, end, group }];
  });
  const groups = [...new Set(seen.map((one) => one.group))].sort();
  const placed = new Map<string, Placed>();
  let lanes = 0;
  for (const group of groups) {
    const ends: number[] = [];
    for (const one of seen.filter((it) => it.group === group).sort((a, b) => a.start - b.start)) {
      const free = ends.findIndex((end) => end <= one.start);
      const lane = free < 0 ? ends.length : free;
      ends[lane] = one.end;
      placed.set(one.key, { from: one.start, to: one.end, lane: lanes + lane });
    }
    lanes += ends.length;
  }
  return { placed, lanes };
}

type Seen = (look: Look) => ReturnType<typeof lanesOf> & { span: [number, number]; now: number };

/** Read by each block, and worked out once for each list and second. */
function seenBy(spec: Timeline, scope: Scope): Seen {
  const read = scope.raw(spec.timeline);
  const whole = scope.names.whole(spec.timeline);
  let last: [unknown, number, ReturnType<Seen>] | undefined;
  return (look) => {
    const [{ value }, now] = [read(look), look.now()];
    if (last && last[0] === value && last[1] === now) return last[2];
    const span = spanOf(spec, now);
    const keyOf = scope.names.keyOf(whole(look));
    const list = Array.isArray(value) ? value : [];
    last = [value, now, { ...lanesOf(list, spec, keyOf, span, now), span, now }];
    return last[2];
  };
}

const share = (at: number, [from, to]: [number, number]) => Math.min(Math.max((at - from) / (to - from), 0), 1) * 100;

interface Block {
  spec: Timeline;
  scope: Scope;
  seen: Seen;
  id: string;
}

const Span = memo(function Span({ spec, scope, seen, id }: Block) {
  const start = (node: HTMLDivElement) => (look: Look) => {
    const { placed, lanes, span } = seen(look);
    const one = placed.get(id);
    mark(node, "data-gone", one ? undefined : "");
    if (!one) return;
    const [left, right] = [share(one.from, span), share(one.to, span)];
    node.style.setProperty("left", `${left.toFixed(3)}%`);
    node.style.setProperty("width", `${(right - left).toFixed(3)}%`);
    node.style.setProperty("top", `${((one.lane / lanes) * 100).toFixed(3)}%`);
    node.style.setProperty("height", `${(100 / lanes).toFixed(3)}%`);
  };
  return (
    <div className="span" ref={scope.write(start)}>
      <div data-part="tile">{spec.as && <Element spec={spec.as} scope={scope} />}</div>
    </div>
  );
});

/** The hours that are written under it, and the line where now is. */
function scale(node: HTMLElement, spec: Timeline, scope: Scope) {
  const [hours, line] = [node.querySelector(".hours") as HTMLElement, node.querySelector(".now") as HTMLElement];
  // A time nobody sees says how wide one is in this theme.
  const probe = node.querySelector(".probe") as HTMLElement;
  let written = "";
  return (look: Look) => {
    const now = look.now();
    // Another theme writes wider.
    scope.worn(look);
    const span = spanOf(spec, now);
    line.style.setProperty("left", `${share(now, span).toFixed(3)}%`);
    mark(line, "data-gone", now >= span[0] && now <= span[1] ? undefined : "");
    const long = (span[1] - span[0]) / HOUR;
    const width = node.clientWidth || 400;
    say(probe, format(span[0], { type: "time" }, scope.units, now)[0]);
    const room = (probe.offsetWidth || 36) + BETWEEN;
    const every = EVERY.find((one) => (width * one) / long >= room) ?? 24;
    const first = new Date(span[0]);
    first.setHours(Math.ceil(first.getHours() / every) * every, 0, 0, 0);
    const at: number[] = [];
    // None is written that would be cut at the end.
    for (let time = first.getTime(); time < span[1]; time += every * HOUR)
      if (time >= span[0] && (width * (100 - share(time, span))) / 100 >= room - BETWEEN) at.push(time);
    const places = at.map((time) => share(time, span));
    const words = at.map((time) => format(time, { type: "time" }, scope.units, now)[0]);
    const key = `${words.join()} ${places.map((one) => one.toFixed(1)).join()}`;
    if (key === written) return;
    written = key;
    while (hours.children.length > at.length) hours.lastElementChild?.remove();
    while (hours.children.length < at.length) hours.append(document.createElement("span"));
    places.forEach((place, i) => {
      const label = hours.children[i] as HTMLElement;
      label.style.setProperty("left", `${place.toFixed(2)}%`);
      say(label, words[i]);
    });
  };
}

function Blocks({ rows, keys, spec, scope }: { rows: Rows; keys: string[]; spec: Timeline; scope: Scope }) {
  const seen = useMemo(() => seenBy(spec, scope), [spec, scope]);
  return keys.map((key) => <Span key={key} id={key} spec={spec} scope={rows.scope(key)} seen={seen} />);
}

/** Things that last, on a time scale with a line for now. */
export function TimelineElement({ spec, scope }: { spec: Timeline; scope: Scope }) {
  const { rows, listed } = useListed(spec.timeline, spec as never, scope);
  const ref = useMemo(() => {
    let redraw = () => {};
    // Another width has room for another number of hours.
    const observer = new ResizeObserver(() => redraw());
    const start = (node: HTMLDivElement) => {
      const [write, seen, read] = [scale(node, spec, scope), seenBy(spec, scope), scope.raw(spec.timeline)];
      const readState = scope.states(spec.state);
      let again: Look | undefined;
      redraw = () => again && write(again);
      observer.observe(node);
      // A font that comes late, or another size, makes a time wider.
      observer.observe(node.querySelector(".probe") as Element);
      return (look: Look) => {
        again = look;
        write(look);
        const { value, isOld } = read(look);
        mark(node, "data-nothing", seen(look).placed.size === 0 ? "" : undefined);
        mark(node, "data-old", isOld && Array.isArray(value) ? "" : undefined);
        mark(node, "data-unknown", Array.isArray(value) ? undefined : "");
        scope.means(node, ...readState(look));
      };
    };
    const write = scope.write(start);
    return (node: HTMLDivElement | null) => {
      const stop = write(node);
      return () => {
        stop?.();
        observer.disconnect();
      };
    };
  }, [spec, scope]);
  return (
    <div className="timeline" {...common(spec)} ref={ref}>
      <div className="field">
        <Blocks rows={rows} keys={listed.keys} spec={spec} scope={scope} />
        <Line part="label" template={spec.empty ?? "Nothing to show"} scope={scope} rest={NONE} />
        <span className="unknown" data-part="label">
          {UNKNOWN}
        </span>
        <i className="now" />
      </div>
      <span className="probe" data-part="label" aria-hidden="true" />
      <div className="hours" data-part="label" />
    </div>
  );
}
const NONE = { "data-drop": undefined, style: undefined };

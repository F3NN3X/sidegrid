import { memo, useCallback, useId, useMemo } from "react";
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
import { Behind } from "./behind";

const [MINUTE, HOUR] = [60_000, 3_600_000];
/** Hours between the times that are written, and the px between two of those. */
const [EVERY, BETWEEN] = [[1, 2, 3, 4, 6, 12, 24], 10];
/** The px that one below another has at least, so its name can be read. */
const LINE = 24;

/** The time as it is drawn: another one each minute, so nothing moves each second. */
const nowOf = (look: Look) => Math.floor(look.now() / MINUTE) * MINUTE;

type Ends = [from: number, to: number];
/** Where what is seen begins and ends: today, or so many hours before and after now. */
function spanOf({ span = [-1, 8] }: Timeline, scope: Scope): (look: Look, now: number) => Ends {
  if (span === "day")
    return (_, now) => {
      const from = new Date(now).setHours(0, 0, 0, 0);
      // Not always 24 hours: twice a year the clock is changed.
      return [from, new Date(from).setHours(24, 0, 0, 0)];
    };
  const [first, last] = span.map((end) => (typeof end === "string" ? scope.raw(end) : () => ({ value: end })));
  return (look, now) => {
    const [from, to] = [first(look).value, last(look).value].map(Number);
    const start = Number.isFinite(from) ? from : -1;
    return [now + start * HOUR, now + Math.max(Number.isFinite(to) ? to : 8, start + 1) * HOUR];
  };
}

interface Placed {
  from: number;
  to: number;
  lane: number;
  /** How many share the room there. */
  lanes: number;
}

/**
 * The lane of everything that is seen, by the name its row has. Those that overlap get one each, and one that overlaps with none has all
 * the room. With a field that names the lane, those of one name stay together. `least` is how long the shortest is drawn.
 */
function lanesOf(
  list: unknown[],
  { spec, keyOf, shown }: { spec: Timeline; keyOf: string; shown: ReadonlySet<string> },
  [from, to]: Ends,
  { now, least }: { now: number; least: number },
) {
  const time = (item: unknown, field: string) => {
    const at = within(item, field.split("."), "id");
    return typeof at === "number" && Number.isFinite(at) ? at : undefined;
  };
  const seen = named(list, keyOf).flatMap(({ key, item }) => {
    const start = time(item, spec.at);
    // Without an end it lasts until now.
    const end = time(item, spec.to) ?? Math.max(now, start ?? now);
    if (start === undefined || start >= to || end <= from || !shown.has(key)) return [];
    const group = spec.lane ? String(within(item, spec.lane.split("."), "id") ?? "") : "";
    return [{ key, start, end, group }];
  });
  const placed = new Map<string, Placed>();
  const byStart = seen.sort((a, b) => a.start - b.start);
  const lastOf = (one: { start: number; end: number }) => Math.max(one.end, Math.max(one.start, from) + least);
  if (!spec.lane) {
    let [together, ends, until]: [Placed[], number[], number] = [[], [], from];
    for (const one of byStart) {
      if (one.start >= until) [together, ends] = [[], []];
      const free = ends.findIndex((end) => end <= one.start);
      const lane = free < 0 ? ends.length : free;
      const place = { from: one.start, to: lastOf(one), lane, lanes: 1 };
      ends[lane] = place.to;
      until = Math.max(...ends);
      together.push(place);
      for (const other of together) other.lanes = ends.length;
      placed.set(one.key, place);
    }
    return placed;
  }
  let lanes = 0;
  for (const group of [...new Set(seen.map((one) => one.group))].sort()) {
    const ends: number[] = [];
    for (const one of byStart.filter((it) => it.group === group)) {
      const free = ends.findIndex((end) => end <= one.start);
      const lane = free < 0 ? ends.length : free;
      ends[lane] = lastOf(one);
      placed.set(one.key, { from: one.start, to: ends[lane], lane: lanes + lane, lanes: 0 });
    }
    lanes += ends.length;
  }
  for (const one of placed.values()) one.lanes = lanes;
  return placed;
}

type Seen = (look: Look) => { placed: ReturnType<typeof lanesOf>; span: Ends };
/** How high the field is. Who reads it asks for `key`. */
interface Room {
  high: number;
  key: string;
}

/** Read by each block, and worked out once for each list and minute. `keys` are the rows its condition holds for. */
export function seenBy(spec: Timeline, scope: Scope, keys: string[], room: Room): Seen {
  const [read, spanAt] = [scope.raw(spec.timeline), spanOf(spec, scope)];
  const whole = scope.names.whole(spec.timeline);
  const shown = new Set(keys);
  let last: { of: unknown[]; seen: ReturnType<Seen> } | undefined;
  return (look) => {
    look.own(room.key);
    const [{ value }, now] = [read(look), nowOf(look)];
    const span = spanAt(look, now);
    // One without an end lasts until now, which moves nothing else when the span is a day.
    const of = [value, now, ...span, room.high];
    if (last?.of.every((one, i) => one === of[i])) return last.seen;
    const keyOf = scope.names.keyOf(whole(look));
    const list = Array.isArray(value) ? value : [];
    const least = spec.upright && room.high > 0 ? ((span[1] - span[0]) * LINE) / room.high : 0;
    last = { of, seen: { placed: lanesOf(list, { spec, keyOf, shown }, span, { now, least }), span } };
    return last.seen;
  };
}

const share = (at: number, [from, to]: Ends) => Math.min(Math.max((at - from) / (to - from), 0), 1) * 100;

interface Block {
  spec: Timeline;
  scope: Scope;
  seen: Seen;
  id: string;
}

const Span = memo(function Span({ spec, scope, seen, id }: Block) {
  const start = (node: HTMLDivElement) => (look: Look) => {
    const { placed, span } = seen(look);
    const one = placed.get(id);
    mark(node, "data-gone", one ? undefined : "");
    if (!one) return;
    const [start, end] = [share(one.from, span), share(one.to, span)];
    const along = [start, end - start];
    const across = [(one.lane / one.lanes) * 100, 100 / one.lanes];
    const [[left, width], [top, height]] = spec.upright ? [across, along] : [along, across];
    for (const [name, of] of Object.entries({ left, width, top, height }))
      node.style.setProperty(name, `${of.toFixed(3)}%`);
  };
  return (
    <div className="span" ref={scope.write(start)}>
      <div data-part="block">{spec.as && <Element spec={spec.as} scope={scope} />}</div>
    </div>
  );
});

/** The hours that are written under it, and the line where now is. */
function scale(node: HTMLElement, spec: Timeline, scope: Scope) {
  const [hours, line] = [node.querySelector(".hours") as HTMLElement, node.querySelector(".now") as HTMLElement];
  // A time nobody sees says how wide one is in this theme.
  const probe = node.querySelector(".probe") as HTMLElement;
  let written = "";
  const spanAt = spanOf(spec, scope);
  const side = spec.upright ? "top" : "left";
  return (look: Look) => {
    const now = nowOf(look);
    // Another theme writes wider.
    scope.worn(look);
    const span = spanAt(look, now);
    line.style.setProperty(side, `${share(now, span).toFixed(3)}%`);
    mark(line, "data-gone", now >= span[0] && now <= span[1] ? undefined : "");
    const long = (span[1] - span[0]) / HOUR;
    // One of the wide ones: 10 has a digit more than 9.
    say(probe, format(new Date(now).setHours(22, 0), { type: "time" }, scope.units, now)[0]);
    const wide = Math.ceil(probe.offsetWidth) || 36;
    if (spec.upright) node.style.setProperty("--hours", `${wide}px`);
    const size = (spec.upright ? hours.clientHeight : node.clientWidth) || 400;
    const room = ((spec.upright ? probe.offsetHeight : wide) || 14) + BETWEEN;
    const every = EVERY.find((one) => (size * one) / long >= room) ?? 24;
    const first = new Date(span[0]);
    first.setHours(Math.ceil(first.getHours() / every) * every, 0, 0, 0);
    const at: number[] = [];
    // None is written that would be cut at the end.
    for (let time = first.getTime(); time < span[1]; time += every * HOUR)
      if (time >= span[0] && (size * (100 - share(time, span))) / 100 >= room - BETWEEN) at.push(time);
    const places = at.map((time) => share(time, span));
    const words = at.map((time) => format(time, { type: "time" }, scope.units, now)[0]);
    const key = `${words.join()} ${places.map((one) => one.toFixed(1)).join()}`;
    if (key === written) return;
    written = key;
    while (hours.children.length > at.length) hours.lastElementChild?.remove();
    while (hours.children.length < at.length) hours.append(document.createElement("span"));
    places.forEach((place, i) => {
      const label = hours.children[i] as HTMLElement;
      label.style.setProperty(side, `${place.toFixed(2)}%`);
      say(label, words[i]);
    });
  };
}

function Blocks({ rows, keys, spec, seen }: { rows: Rows; keys: string[]; spec: Timeline; seen: Seen }) {
  return keys.map((key) => <Span key={key} id={key} spec={spec} scope={rows.scope(key)} seen={seen} />);
}

/** Things that last, on a time scale with a line for now. */
export function TimelineElement({ spec, scope }: { spec: Timeline; scope: Scope }) {
  const { rows, listed } = useListed(spec.timeline, spec as never, scope);
  const id = useId();
  const room = useMemo<Room>(() => ({ high: 0, key: `timeline ${id}` }), [id]);
  const seen = useMemo(() => seenBy(spec, scope, listed.keys, room), [spec, scope, listed, room]);
  const span = useMemo(() => {
    const spanAt = spanOf(spec, scope);
    return (look: Look) => spanAt(look, nowOf(look));
  }, [spec, scope]);
  const taken = useCallback(
    (look: Look) => [...seen(look).placed.values(), { from: nowOf(look), to: nowOf(look) }],
    [seen],
  );
  const ref = useMemo(() => {
    let redraw = () => {};
    // Another width has room for another number of hours.
    let field: Element | null = null;
    const measured = () => {
      const high = field?.clientHeight ?? 0;
      if (high === room.high) return;
      room.high = high;
      scope.changed([room.key]);
    };
    const observer = new ResizeObserver(() => {
      measured();
      redraw();
    });
    const start = (node: HTMLDivElement) => {
      const [write, read] = [scale(node, spec, scope), scope.raw(spec.timeline)];
      field = node.querySelector(".field");
      measured();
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
  }, [spec, scope, seen, room]);
  return (
    <div
      className="timeline"
      {...common(spec)}
      data-upright={spec.upright ? "" : undefined}
      data-twelve={scope.units.clock === "12" ? "" : undefined}
      ref={ref}
    >
      <div className="field">
        {spec.behind && <Behind given={spec.behind} {...{ span, taken, scope }} isUpright={spec.upright === true} />}
        <Blocks rows={rows} keys={listed.keys} spec={spec} seen={seen} />
        <Line part="label" template={spec.empty ?? "Nothing to show"} scope={scope} rest={NONE} />
        <span className="unknown" data-part="label">
          {UNKNOWN}
        </span>
        <i className="now" data-part="now" />
      </div>
      <span className="probe" data-part="label" aria-hidden="true" />
      <div className="hours" data-part="label" />
    </div>
  );
}
const NONE = { "data-drop": undefined, style: undefined };

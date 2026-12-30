import { useId } from "react";
import type { Number as NumberSpec } from "../../../formats/types";
import { both } from "../../actions/use";
import type { Scope, Shown } from "../../scope";
import type { Look } from "../../values/readers";
import { MISSING } from "../../values/reading";
import { zoneOf } from "../../values/zone";
import { mark, say, states } from "../../write";
import { common } from "../common";
import { draggedTo } from "../dragged";
import { firstOf } from "./first";
import { Live } from "./live";

/**
 * A value with its unit. Behind it, unseen, stands the widest it can become: a number that changes never moves what is beside it, and
 * never needs another size.
 */
export function Figure() {
  return (
    <>
      <span className="value">
        <span data-part="number">
          <Digits />
        </span>
        <span data-part="unit" />
      </span>
      <span className="value room" aria-hidden="true">
        <span data-room="number">
          <Digits />
        </span>
        <span data-part="unit" />
      </span>
    </>
  );
}

/** A number and what stands after its point, which a theme can write smaller. */
const Digits = () => (
  <>
    <span />
    <span data-part="decimals" />
  </>
);

/** Writes a number, in its two parts when it is one. Whether it was another. */
function put(node: Element, text: string, { how }: Shown): boolean {
  const [, whole, rest] = (how.way.type !== "time" && /^(-?[\d ,]+)(\.\d+)$/.exec(text)) || ["", text, ""];
  return [say(node.children[0], whole), say(node.children[1], rest)].includes(true);
}

/** What a value can mean, the worst first. */
const MEANS = ["danger", "warning", "normal"];

/** What writes a value into a node that holds a figure. */
export function figure(node: Element, scope: Scope, isBare = false): (now: Shown, given?: string[]) => void {
  const [number, unit, room, roomUnit] = node.querySelectorAll(".value > span");
  let of: string | undefined;
  let knew = 0;
  return (now, given = []) => {
    put(number, now.text, now);
    say(unit, isBare ? "" : now.unit);
    mark(number, "data-state", states(now.state, ...given));
    // What lies round the whole of it, such as light, goes by that.
    const means = MEANS.find((one) => now.state === one || given.includes(one));
    mark(number.parentElement as Element, "data-means", means);
    scope.means(node, now.state, ...given);
    mark(node, "data-role", now.role);
    mark(node, "data-old", now.isOld ? "" : undefined);
    // How wide it can become is told by the value and by its highest, each once: when it is there for the first time. After that
    // nothing it says changes a size.
    const knows = Number(now.state !== "missing") + Number(now.ends.high !== undefined);
    if (of === now.name && knows <= knew) return;
    const isFirst = of === undefined;
    const isAnother = of !== now.name;
    [of, knew] = [now.name, knows];
    const [text, own] = now.widest();
    const isOther = [put(room, text, now), say(roomUnit, isBare ? "" : own)].includes(true);
    mark(node, "data-length", String(text.length + (isBare ? 0 : own.length / 2 + 0.3)));
    if (!isFirst && isAnother) scope.reshaped();
    else if (!isFirst && isOther) scope.learnt();
  };
}

/** More than this many per cent say no more than that it is a lot. */
const MOST = 999;

/** By how much a value rose or fell since then, in per cent of what it was, in the place of what it is. */
function changeOf({ number, change, ...differs }: NumberSpec, key: string, scope: Scope): (look: Look) => Shown {
  const back = typeof change === "string" ? scope.value(change) : undefined;
  const minutes = (look: Look) => (back ? Number(back(look).value) || 0 : Number(change));
  const read = scope.past(number, differs, minutes, key);
  return (look) => {
    const { now, points, from, to } = read(look);
    const before = firstOf(points, from, to);
    const per = before && typeof now.value === "number" ? ((now.value - before) / Math.abs(before)) * 100 : Number.NaN;
    const by = Math.min(Math.round(Math.abs(per)), MOST);
    // Half a per cent isn't rounded up to one: under one nothing is said.
    const [text, unit] = Math.abs(per) >= 1 ? [`${per > 0 ? "▲" : "▼"} ${by}`, "%"] : ["", ""];
    const widest = (): [string, string] => [`▲ ${MOST}`, "%"];
    return { ...now, ...MISSING, value: per, text, unit, state: "normal", role: "lit", ends: {}, widest };
  };
}

/** What a fader or a bar is dragged to now. Undefined while nobody does. */
function draggedOf(raw: string, scope: Scope): (look: Look) => Shown | undefined {
  const { names, fingers } = scope;
  let value: number | undefined;
  const [whole, read] = [names.whole(raw), scope.value(raw, {}, () => value)];
  return (look) => {
    const place = names.placeOf(whole(look));
    look.own(draggedTo(place));
    value = fingers.dragged.get(place);
    return value === undefined ? undefined : read(look);
  };
}

interface Props {
  spec: NumberSpec;
  /** Where a time is told, for an element that has one. */
  zone?: string;
  /** It belongs to another element, and is none of the widget's file. */
  isInside?: boolean;
  scope: Scope;
}

export function NumberElement({ spec, zone, isInside, scope }: Props) {
  const key = useId();
  const given = spec.live ? { format: "int" as const, ...spec } : spec;
  let timer: ReturnType<typeof setTimeout> | undefined;
  const start = (node: HTMLDivElement) => {
    const plain = () =>
      scope.value(spec.number, given, undefined, zone === undefined ? undefined : zoneOf(zone, scope));
    const [read, readState, update] = [
      spec.above !== undefined
        ? scope.above(spec.number, spec.above)
        : spec.change !== undefined
          ? changeOf(spec, key, scope)
          : plain(),
      scope.states(spec.state),
      figure(node, scope, spec.bare),
    ];
    if (!spec.live) return (look: Look) => update(read(look), readState(look));
    const live = new Live();
    const readDragged = spec.dragged === undefined ? undefined : draggedOf(spec.dragged, scope);
    let isDragged = false;
    let states: string[] = [];
    const write = () => {
      clearTimeout(timer);
      const { say: now, again } = live.look(performance.now());
      if (now) {
        mark(node, "data-word", now.unit === "" ? "" : undefined);
        update(now, states);
      }
      timer = again === undefined ? undefined : setTimeout(write, again);
    };
    return (look: Look) => {
      states = readState(look);
      const now = read(look);
      live.tell(now, performance.now(), states.includes("off"));
      const set = readDragged?.(look);
      if (set) {
        clearTimeout(timer);
        isDragged = true;
        mark(node, "data-word", undefined);
        // Under its own name, so nothing is measured again.
        return update({ ...set, name: now.name });
      }
      if (isDragged) live.again();
      isDragged = false;
      write();
    };
  };
  const ends = () => () => clearTimeout(timer);
  return (
    <div
      className="number"
      {...(!isInside && common(spec))}
      data-size={spec.size}
      data-align={spec.align}
      ref={both(scope.write(start), ends)}
    >
      <Figure />
    </div>
  );
}

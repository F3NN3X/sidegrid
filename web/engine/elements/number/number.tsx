import type { Number as NumberSpec } from "../../../formats/types";
import type { Scope, Shown } from "../../scope";
import type { Look } from "../../values/readers";
import { zoneOf } from "../../values/zone";
import { mark, say, states } from "../../write";
import { common } from "../common";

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

/** What writes a value into a node that holds a figure. */
export function figure(node: Element, scope: Scope, isBare = false): (now: Shown, given?: string[]) => void {
  const [number, unit, room, roomUnit] = node.querySelectorAll(".value > span");
  let of: string | undefined;
  let knew = 0;
  return (now, given = []) => {
    put(number, now.text, now);
    say(unit, isBare ? "" : now.unit);
    mark(number, "data-state", states(now.state, ...given));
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

interface Props {
  spec: NumberSpec;
  /** Where a time is told, for an element that has one. */
  zone?: string;
  /** It belongs to another element, and is none of the widget's file. */
  isInside?: boolean;
  scope: Scope;
}

export function NumberElement({ spec, zone, isInside, scope }: Props) {
  const start = (node: HTMLDivElement) => {
    const [read, readState, update] = [
      scope.value(spec.number, spec, undefined, zone === undefined ? undefined : zoneOf(zone, scope)),
      scope.states(spec.state),
      figure(node, scope, spec.bare),
    ];
    return (look: Look) => update(read(look), readState(look));
  };
  return (
    <div
      className="number"
      {...(!isInside && common(spec))}
      data-size={spec.size}
      data-align={spec.align}
      ref={scope.write(start)}
    >
      <Figure />
    </div>
  );
}

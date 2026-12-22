import { useId } from "react";
import type { Blocks } from "../../../formats/types";
import type { Scope, Shown } from "../../scope";
import type { Point } from "../../values/past";
import type { Look } from "../../values/readers";
import { reading } from "../../values/reading";
import { mark } from "../../write";
import { common } from "../common";

/** The mean of the readings in each block. Where none came, the one before holds; after a gap there is none. */
function means(points: Point[], from: number, to: number, count: number): (number | undefined)[] {
  const all = Array.from({ length: count }, () => ({ sum: 0, count: 0, endsInGap: false }));
  let before: number | undefined;
  for (const [at, value] of points) {
    const i = Math.floor(((at - from) / (to - from)) * count);
    if (i < 0) before = value ?? undefined;
    else {
      const block = all[Math.min(i, count - 1)];
      block.endsInGap = value === null;
      if (value !== null) {
        block.sum += value;
        block.count++;
      }
    }
  }
  return all.map((block) => {
    const mean = block.count > 0 ? block.sum / block.count : block.endsInGap ? undefined : before;
    before = block.endsInGap ? undefined : mean;
    return mean;
  });
}

const plain = (text: unknown) => String(text).trim().toLowerCase();

/** What a block means whose readings were this, from 0 to 1. One that wasn't well all of the time isn't. */
function wellOf({ value, how: { info } }: Shown, word: string) {
  const isSwitch = typeof value === "boolean" || info.type === "bool";
  const says = (is: boolean) =>
    [String(is), info.map?.[String(is)], is ? "on" : "off"].some((one) => plain(one) === word);
  const good = isSwitch && says(false) && !says(true) ? 0 : 1;
  return (mean: number) => (mean === good ? "ok" : "danger");
}

/** A value's past as blocks side by side, each in the colour of its level. */
export function BlocksElement({ spec, scope }: { spec: Blocks; scope: Scope }) {
  const key = useId();
  const start = (node: HTMLDivElement) => {
    const { minutes = 30, count = 40 } = spec;
    const span = typeof minutes === "number" ? undefined : scope.value(minutes);
    const minutesOf = (look: Look) => (span ? Number(span(look).value) || 30 : Number(minutes));
    // A word is well or it isn't: 1 or 0. On and off are kept as those by the server, and stay what they are.
    const well = spec.well === undefined ? undefined : scope.text(spec.well);
    let word: string | undefined;
    const numbered = ({ value, text, state }: Shown) => {
      if (state === "missing" || word === undefined) return null;
      return Number(typeof value === "boolean" ? value : [value, text].some((one) => plain(one) === word));
    };
    const read = scope.past(spec.blocks, spec, minutesOf, key, numbered);
    node.append(...Array.from({ length: count }, () => document.createElement("i")));
    node.style.setProperty("--count", String(count));
    return (look: Look) => {
      // While nobody knows the word, nothing can be said to be well or not.
      const said = well?.(look);
      word = said && said.known > 0 ? plain(said.text) : undefined;
      const { now, points, from, to } = read(look);
      const { how, ends, value } = now;
      const isWell = word === undefined || typeof value === "number" ? undefined : wellOf(now, word);
      const scale = { ends, around: { low: ends.low ?? 0, high: ends.high ?? 0 } };
      means(points, from, to, count).forEach((mean, i) => {
        // The points have been multiplied as the value was: a reading does that once more.
        const read = () => reading((mean ?? 0) / how.times, how, scale, scope.units, 0).role;
        const isUnsaid = well !== undefined && word === undefined;
        const role = isWell ? isWell(mean ?? 0) : read();
        mark(node.children[i], "data-role", mean === undefined || isUnsaid ? undefined : role);
      });
      mark(node, "data-old", now.isOld ? "" : undefined);
      const own = isWell && numbered(now);
      scope.means(node, now.state, isWell && typeof own === "number" ? isWell(own) : undefined);
    };
  };
  return <div className="blocks" aria-hidden="true" {...common(spec)} ref={scope.write(start)} />;
}

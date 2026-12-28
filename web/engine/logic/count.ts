// The counts of a widget, for my: how many items of a list something is true of.
import type { StateWord, Widget } from "../../formats/types";
import type { Read, Scope, Shown } from "../scope";
import type { Look } from "../values/readers";
import { SHARES } from "../values/reading";
import { Rows } from "../values/rows";
import { isWell, plain } from "./well";

type Count = NonNullable<Widget["counts"]>[string];

/** The most items that are looked at. */
const MOST = 1000;

let last = 0;

/** Whether anything says from where on a number is no longer ok. One about the share of a scale can't without its end. */
function hasLevels({ how, ends }: Shown): boolean {
  const levels = how.card.levels ?? how.levels;
  return typeof levels === "string" && SHARES.includes(levels) ? ends.high !== undefined : levels !== undefined;
}

/** What a value means, as it is coloured. Empty: nothing judges it. Undefined: nobody knows the value, or not any more. */
function meaningOf(shown: Shown, well: string | undefined): StateWord | "" | undefined {
  if (shown.state === "missing" || shown.isOld) return undefined;
  const good = well === undefined ? undefined : isWell(shown, well);
  if (good !== undefined) return good ? "ok" : "danger";
  if (shown.state !== "" && shown.state !== "normal") return shown.state;
  return typeof shown.value === "number" && hasLevels(shown) ? "ok" : "";
}

/** Reads one count. Undefined while nobody can say how many there are. */
function counting(spec: Count, scope: Scope): Read<number | undefined> {
  const { of, where, value, means, well } = spec;
  const id = `count ${++last}`;
  const rows = new Rows(of, { where }, scope, id, MOST);
  const words = means === undefined ? undefined : [means].flat();
  const reads = new WeakMap<Scope, Read<StateWord | "" | undefined>>();
  const make = (row: Scope, name: string): Read<StateWord | "" | undefined> => {
    const read = row.value(name);
    const good = well === undefined ? undefined : row.text(well);
    return (look) => {
      const said = good?.(look);
      const word = said && said.known > 0 ? plain(said.text) : "";
      return meaningOf(read(look), word || undefined);
    };
  };
  const list = scope.raw(of);
  return (look) => {
    const { keys, all, isKnown } = rows.read(look);
    if (!isKnown || list(look).isOld) return undefined;
    if (value === undefined) return all;
    // The list itself tells when a row is another, so nothing waits for one of them.
    const quiet: Look = { ...look, own: (key) => !key.startsWith(`row ${id} `) && look.own(key) };
    const meanings = keys.map((key) => {
      const row = rows.scope(key);
      const read = reads.get(row) ?? make(row, value);
      reads.set(row, read);
      return read(quiet);
    });
    const known = meanings.filter((one) => one !== undefined);
    if (known.length === 0 && all > 0) return undefined;
    return words ? known.filter((one) => one !== "" && words.includes(one)).length : known.length;
  };
}

/** All counts of a widget as they are now, by what they are remembered as. */
export function countsOf({ counts = {} }: Widget, scope: Scope): Read<[id: string, count: number | undefined][]> {
  const all = Object.entries(counts).map(([id, one]) => [id, counting(one, scope)] as const);
  return (look) => all.map(([id, read]) => [id, read(look)]);
}

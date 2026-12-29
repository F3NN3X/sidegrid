// Made-up values in the place of those of now, for a picture that has to say what is on it when nothing is there yet. They are only here in
// this window: nothing is sent. Loaded when somebody first wants them.
import type { Source, Values } from "../../engine/source.ts";
import type { Source as SourceFile, WireValue } from "../../formats/types.ts";
import { historyOf, NOW, nowOf, pictureOf, playedOf, type Sample, valuesOf } from "../../picture/samples.ts";
import { isOtherPc } from "../pick/sensors/own.ts";
import { withPlaces } from "./place.ts";

/** What the server or the library has, and no value that is made up. */
const REAL = /^(files|mine)\/|^https:|^\/api\//;

type Row = Record<string, unknown>;

/** Rows of a list that are there now keep what they are found by: a card can name one of them. */
function withKeys(rows: unknown, now: unknown, key: string): unknown {
  if (!Array.isArray(rows) || !Array.isArray(now)) return rows;
  return rows.map((row: Row, i) => (now[i]?.[key] === undefined ? row : { ...row, [key]: (now[i] as Row)[key] }));
}

export function madeUp(base: Source, known: readonly WireValue[], sample: Sample): Source {
  const all = Object.fromEntries(known.map((value) => [value.id, value]));
  const made = valuesOf([{ values: all } as unknown as SourceFile], sample, []);
  /** What is made up for a place of the weather is what is made up for the weather. */
  const without = (name: string) => {
    const { source = "" } = Object.hasOwn(all, name) ? all[name] : {};
    const whole = isOtherPc(source) ? undefined : withPlaces(source);
    return whole ? whole + name.slice(source.length) : name;
  };
  /** Each list with the keys of now, the same one as long as those are the same. */
  const lists = new Map<string, { keys: string; rows: unknown }>();
  const get = (name: string) => {
    const about = Object.hasOwn(all, name) ? all[name] : undefined;
    // Nobody can say what it is, so nobody can make it up.
    if (!about) return base.values.get(name);
    const value = made.get(without(name).replace("*", "sidegrid-1"));
    // It names a row, and those keep their names.
    if (about.type === "id") return base.values.get(name) ?? value;
    if (about.type !== "list") return value;
    const [now, key] = [base.values.get(name), about.key ?? "id"];
    const keys = Array.isArray(now) ? JSON.stringify(now.map((row: Row | null) => row?.[key])) : "";
    const had = lists.get(name);
    if (had?.keys === keys) return had.rows;
    const rows = withKeys(value, now, key);
    lists.set(name, { keys, rows });
    return rows;
  };
  const values: Values = { ...pickOf(base.values), get, age: () => 0 };
  return {
    ...base,
    values,
    // It stands still: the made-up times are round this one.
    clock: { now: () => NOW, every: () => () => {} },
    history: async (name, minutes, above) => {
      const own = without(name);
      return historyOf(own, minutes, nowOf(own, made, [...known]), above);
    },
    wonder: () => {},
    file: (name, stop) => (REAL.test(name) ? base.file(name, stop) : pictureOf(name)),
    stream: playedOf,
  };
}

const pickOf = ({ listen, state, onStates }: Values): Pick<Values, "listen" | "state" | "onStates"> => ({
  listen,
  state,
  onStates,
});

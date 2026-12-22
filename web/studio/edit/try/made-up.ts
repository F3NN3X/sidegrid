// Made-up values in the place of those of now, to see how a screen does with them. They are only here in this window: nothing is sent, and
// what is asked of the server for a screen is asked as always. Loaded when somebody first wants them.
import type { Source, Values } from "../../../engine/source.ts";
import type { Source as SourceFile, WireValue } from "../../../formats/types.ts";
import { historyOf, NOW, nowOf, pictureOf, playedOf, type Sample, valuesOf } from "../../../picture/samples.ts";
import type { Trying } from "./trying.ts";

const SAMPLES: Record<Exclude<Trying, "now" | "nothing">, Sample> = { long: "long", top: "largest" };

/** What gives the time goes on when nothing else is there. */
const CLOCK = "clock";
/** What the server or the library has, and no value that is made up. */
const REAL = /^(files|mine)\/|^https:|^\/api\//;

type Row = Record<string, unknown>;

/** Nobody knows anything, but what time it is. */
function nothing(base: Source, known: readonly WireValue[]): Source {
  const { values } = base;
  const goesOn = new Set(known.filter(({ source }) => source === CLOCK).map(({ id }) => id));
  return {
    ...base,
    values: {
      listen: (name, listener) => (goesOn.has(name) ? values.listen(name, listener) : () => {}),
      get: (name) => (goesOn.has(name) ? values.get(name) : null),
      age: () => 0,
    },
    history: async () => undefined,
    wonder: () => {},
  };
}

/** Rows of a list that are there now keep what they are found by: a card can name one of them. */
function withKeys(rows: unknown, now: unknown, key: string): unknown {
  if (!Array.isArray(rows) || !Array.isArray(now)) return rows;
  return rows.map((row: Row, i) => (now[i]?.[key] === undefined ? row : { ...row, [key]: (now[i] as Row)[key] }));
}

function madeUp(base: Source, known: readonly WireValue[], sample: Sample): Source {
  const all = Object.fromEntries(known.map((value) => [value.id, value]));
  const made = valuesOf([{ values: all } as unknown as SourceFile], sample, []);
  /** Each list with the keys of now, the same one as long as those are the same. */
  const lists = new Map<string, { keys: string; rows: unknown }>();
  const get = (name: string) => {
    const about = Object.hasOwn(all, name) ? all[name] : undefined;
    // Nobody can say what it is, so nobody can make it up.
    if (!about) return base.values.get(name);
    const value = made.get(name.replace("*", "sidegrid-1"));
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
    history: async (name, minutes) => historyOf(name, minutes, nowOf(name, made, [...known])),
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

export const tried = (base: Source, known: readonly WireValue[], trying: Exclude<Trying, "now">): Source =>
  trying === "nothing" ? nothing(base, known) : madeUp(base, known, SAMPLES[trying]);

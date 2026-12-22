// A card that shows several connections of one plugin: what stands for each of them, its lists joined, and its numbers added up the way
// the value says. Pure.
import type { Value, WireShownConnection } from "../../formats/types";
import type { Placed } from "./names";
import type { Info } from "./reading";

/** A connection that is shown, with what stands in front of its values. */
export interface Shown extends Pick<WireShownConnection, "id" | "name"> {
  source: string;
}

/** The connections of a card that shows several, in the user's order. Undefined for one that shows one. `source`: what the card's
 * widget says it reads, when that is not its own package. */
export function shownOn(
  { connections, widget }: Placed,
  all: readonly WireShownConnection[],
  source?: string,
): Shown[] | undefined {
  if (connections === undefined) return undefined;
  const from = source ?? `pkg.${widget?.split("/")[0]}`;
  const own = all.filter(({ id, of }) => of === from && (connections === "all" || connections.includes(id)));
  return own.map(({ id, name }) => ({ id, name, source: `${from}.${id}` }));
}

/** What each of them is, as an item of the list `connections`. */
export const FIELDS: Readonly<Record<string, Info>> = {
  id: { type: "id" },
  name: { type: "text" },
  state: {
    type: "word",
    states: { ok: "ok", waiting: "info", stopped: "danger" },
    map: { ok: "Connected", waiting: "Waiting", stopped: "Not connected" },
  },
};

/** The rows of one list of each connection. Each has the connection it is from, and that in its key too: two can have the same row. */
export function joinedRows(lists: [Shown, unknown][], key: string): unknown[] | undefined {
  const known = lists.filter((one): one is [Shown, unknown[]] => Array.isArray(one[1]));
  if (known.length === 0) return undefined;
  return known.flatMap(([{ id }, rows]) =>
    rows.map((row) => {
      if (!row || typeof row !== "object") return row;
      const own = (row as Record<string, unknown>)[key];
      return { ...row, from: id, key: own === undefined || own === null ? undefined : `${id}.${own}` };
    }),
  );
}

/** One number of those of all connections. Undefined when none has any, or when nobody says how. */
export function together(all: unknown[], how: Value["together"]): number | undefined {
  const numbers = all.filter((one): one is number => typeof one === "number" && Number.isFinite(one));
  if (numbers.length === 0 || !how) return undefined;
  if (how === "max") return Math.max(...numbers);
  if (how === "min") return Math.min(...numbers);
  const sum = numbers.reduce((a, b) => a + b, 0);
  return how === "sum" ? sum : sum / numbers.length;
}

// Widgets of the user's own, made from another one.
import type { Piece, Widget, WireMakeCopy } from "../../formats/types.ts";
import type { Around } from "../draw/around.ts";
import { ask } from "../server.ts";
import { onTheirWay } from "./on-its-way.ts";
import { files } from "./use.ts";
import { copy, GONE, idFor, type Kind, MINE, type Not, pathOf, versionWhenBack, whyNot } from "./whole.ts";

export const idOf = (name: string) => name.slice(MINE.length);

/**
 * Changes that are typed and not saved yet go with it: to a widget, or to a theme. Why they can't, or undefined. One with mistakes stays as
 * it was saved last.
 */
export async function saved(
  name: string,
  kind: "widgets" | "pieces" | "changes" = "widgets",
): Promise<string | undefined> {
  if (!name.startsWith(MINE)) return undefined;
  const waits = await files.save(kind, kind === "changes" ? name : idOf(name));
  return waits && waits.is !== "refused" ? "Couldn't save recent changes. Try again." : undefined;
}

async function copied(id: string, asked: WireMakeCopy, onAway?: () => void): Promise<Not | undefined> {
  const not = await copy("widgets", id, asked);
  if (not?.code !== GONE || !onAway) return not;
  onAway();
  // It can be there although no answer came.
  return (await versionWhenBack("widgets", id)) === undefined ? not : undefined;
}

type Made = { name: string } | { why: string };

/** One of the user's own by this title, under the first name that is free. `make` gives why it isn't there. */
async function named(
  title: string,
  ids: Iterable<string>,
  what: string,
  make: (id: string) => Promise<Not | undefined>,
): Promise<Made> {
  const taken = new Set(ids);
  for (const id of onTheirWay) taken.add(id);
  for (;;) {
    const id = idFor(title, taken, what);
    onTheirWay.add(id);
    const not = await make(id).finally(() => onTheirWay.delete(id));
    if (!not) return { name: MINE + id };
    // Another window was first with this name.
    if (not.code !== "stale" || taken.has(id)) return { why: not.say };
    taken.add(id);
  }
}

const idsIn = ({ widgets }: Pick<Around, "widgets">) =>
  [...widgets.keys()].filter((name) => name.startsWith(MINE)).map(idOf);

/** Saves it as a file that isn't there yet. */
const begin = (kind: Kind, doc: object, onAway: () => void) => async (id: string) => {
  const headers = { "content-type": "application/json", "If-None-Match": "*" };
  const not = await whyNot(ask(pathOf(kind, id), { method: "PUT", headers, body: JSON.stringify(doc) }));
  if (not?.code !== GONE) return not;
  onAway();
  return (await versionWhenBack(kind, id)) === undefined ? not : undefined;
};

/** One that is made here, and from no other. `onAway`: as below. */
export const makeNew = (widget: Widget, around: Pick<Around, "widgets">, onAway: () => void): Promise<Made> =>
  named(widget.title, idsIn(around), "widget", begin("widgets", widget, onAway));

/** A shared part, in the same way. */
export const makeShared = (piece: Piece, { pieces }: Pick<Around, "pieces">, onAway: () => void): Promise<Made> =>
  named(piece.title, pieces.keys(), "part", begin("pieces", piece, onAway));

/** The server says in the copy of a plugin's widget whose values it reads. */
export async function makeOwn(
  from: string,
  title: string,
  around: Around,
  /** The server went away while it was copying. The answer comes when it is back. Left out, there is none then. */
  onAway?: () => void,
): Promise<Made> {
  const waits = await saved(from);
  if (waits) return { why: waits };
  return named(title, idsIn(around), "widget", (id) => copied(id, { from, title }, onAway));
}

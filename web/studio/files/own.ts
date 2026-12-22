// Widgets of the user's own, made from another one.
import type { WireMakeCopy } from "../../formats/types.ts";
import type { Around } from "../draw/around.ts";
import { onTheirWay } from "./on-its-way.ts";
import { files } from "./use.ts";
import { copy, GONE, idFor, MINE, type Not, versionWhenBack } from "./whole.ts";

export const idOf = (name: string) => name.slice(MINE.length);

/** Changes that are typed and not saved yet go with it. Why they can't, or undefined. One with mistakes stays as it was saved last. */
export async function saved(name: string): Promise<string | undefined> {
  if (!name.startsWith(MINE)) return undefined;
  const waits = await files.save("widgets", idOf(name));
  return waits && waits.is !== "refused" ? "Its last changes can't be saved now." : undefined;
}

async function copied(id: string, asked: WireMakeCopy, onAway?: () => void): Promise<Not | undefined> {
  const not = await copy("widgets", id, asked);
  if (not?.code !== GONE || !onAway) return not;
  onAway();
  // It can be there although no answer came.
  return (await versionWhenBack("widgets", id)) === undefined ? not : undefined;
}

/** The server says in the copy of a plugin's widget whose values it reads. */
export async function makeOwn(
  from: string,
  title: string,
  around: Around,
  /** The server went away while it was copying. The answer comes when it is back. Left out, there is none then. */
  onAway?: () => void,
): Promise<{ name: string } | { why: string }> {
  const waits = await saved(from);
  if (waits) return { why: waits };
  const taken = new Set([...around.widgets.keys()].filter((name) => name.startsWith(MINE)).map(idOf));
  for (const id of onTheirWay) taken.add(id);
  for (;;) {
    const id = idFor(title, taken, "widget");
    onTheirWay.add(id);
    const not = await copied(id, { from, title }, onAway).finally(() => onTheirWay.delete(id));
    if (!not) return { name: MINE + id };
    // Another window was first with this name.
    if (not.code !== "stale" || taken.has(id)) return { why: not.say };
    taken.add(id);
  }
}

// Makes the copy for another size: the server copies the screen with its files, and what lies elsewhere in it is saved over that.

import type { Size } from "../../../engine/grid/place.ts";
import type { Card, Displays, Page, Pinned, Screen } from "../../../formats/types.ts";
import type { Change } from "../../files/document.ts";
import { files } from "../../files/use.ts";
import {
  copy,
  GONE,
  MINE,
  NOT_THERE,
  type Not,
  pathOf,
  throwAway,
  versionOf,
  versionWhenBack,
  whyNot,
} from "../../files/whole.ts";
import { ask } from "../../server.ts";
import { isAway } from "../around.ts";
import { type Arranged, arrange } from "./arrange.ts";

interface Asked {
  /** The screen it is made from, by name. */
  from: string;
  /** What the new one is called, by id. */
  to: string;
  title: string;
  size: Size;
  widgets: Readonly<Record<string, unknown>>;
  /** What was found for it, and for which screen. */
  screen: Screen;
  found: Arranged;
  /** The server went away while it was copying. The answer comes when it is back. */
  onAway: () => void;
}

/** Why there is none. Undefined: it is there. */
export async function make({ from, to, title, onAway, ...asked }: Asked): Promise<string | undefined> {
  const waits = from.startsWith(MINE) ? await files.save("screens", from.slice(MINE.length)) : undefined;
  if (waits) return waits.is === "refused" ? "Its last changes have mistakes. Put those right first." : NOT_THERE;
  const not = await copy("screens", to, { from, title });
  if (not?.code === GONE) onAway();
  // It can be there although no answer came.
  if (not && !(not.code === GONE && (await versionWhenBack("screens", to)) !== undefined)) return not.say;
  for (;;) {
    const why = await arranged(to, asked);
    if (!why) return undefined;
    if (why.code !== GONE) {
      // As it is now it is a copy that nobody asked for.
      const { version } = await versionOf("screens", to);
      if (version) await throwAway("screens", to, version);
      return why.say;
    }
    onAway();
    if ((await versionWhenBack("screens", to)) === undefined) return why.say;
  }
}

/** All of a screen that says where its cards can lie. */
const lies = ({ size, grid, pinned = [], pages }: Screen) =>
  JSON.stringify([
    [size.width, size.height, grid.columns, grid.rows, grid.gap, grid.pad],
    pinned.map(({ id, widget, at, off, mode, edge, size, inset, pages }) => [
      ...[id, widget, at, off, mode, edge, size, inset, pages],
    ]),
    pages.map(({ id, pinned, cards }) => [
      ...[id, pinned],
      cards.map(({ id, widget, at, off, scale }) => [id, widget, at, off, scale]),
    ]),
  ]);

/** The copy with everything where it was found to lie. The rest is the copy's: its own files have another name in it. */
function lying(copy: Screen, { size, grid, pinned, pages }: Screen): Screen {
  let from: Page = copy.pages[0];
  const own = pages.map((page): Page => {
    const same = copy.pages.find(({ id }) => id === page.id);
    // A new one comes after the one it was split from, and has all of that but what was left out.
    from = same ?? from;
    const like = Object.fromEntries(Object.entries(from).filter(([key]) => key in page)) as Page;
    const cards = page.cards.map(({ id, at }) => ({ ...(from.cards.find((card) => card.id === id) as Card), at }));
    return { ...like, id: page.id, title: page.title, cards };
  });
  const stays = copy.pinned?.map((item, i): Pinned => {
    const { at, pages: on } = pinned?.[i] ?? item;
    return { ...item, ...(at && { at }), ...(on && { pages: on }) };
  });
  return { ...copy, size, grid, ...(stays && { pinned: stays }), pages: own as Screen["pages"] };
}

async function arranged(
  id: string,
  { size, widgets, screen, found: before }: Omit<Asked, "from" | "to" | "title" | "onAway">,
): Promise<Not | undefined> {
  const path = pathOf("screens", id);
  const answer = await ask(path).catch(() => undefined);
  if (isAway(answer)) return { code: GONE, say: NOT_THERE };
  if (!answer.ok) return { code: "refused", say: "It can't be read." };
  const copied = (await answer.json()) as Screen;
  // It was saved, and only the answer was lost.
  if (lies(copied) === lies(before.screen)) return undefined;
  // It can have been changed elsewhere a moment ago.
  const found =
    lies(copied) === lies(screen) ? { screen: lying(copied, before.screen) } : arrange(copied, size, widgets);
  if ("why" in found) return { code: "refused", say: found.why };
  const headers = { "content-type": "application/json", "If-Match": answer.headers.get("etag") ?? "" };
  return whyNot(ask(path, { method: "PUT", headers, body: JSON.stringify(found.screen) }));
}

/** Has a display show it from now on. The page it was held to is one of the screen before. */
export const showOn =
  (display: string, screen: string): Change<Displays> =>
  (doc) =>
    doc.displays.some(({ id }) => id === display)
      ? {
          ...doc,
          displays: doc.displays.map((one) =>
            one.id === display ? { ...one, screen: MINE + screen, page: undefined } : one,
          ),
        }
      : undefined;

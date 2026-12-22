// Makes a new screen, empty or as a copy for another size: the server copies the screen with its files, and what lies elsewhere in it is saved over that.

import type { Size } from "../../../engine/grid/place.ts";
import type { Card, Displays, Page, Pinned, Screen } from "../../../formats/types.ts";
import type { Change } from "../../files/document.ts";
import { onTheirWay } from "../../files/on-its-way.ts";
import { files } from "../../files/use.ts";
import {
  copy,
  GONE,
  idFor,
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
  /** The theme it wears. Left out: that of the one it is made from. */
  theme?: string;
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
  { size, widgets, screen, found: before, theme }: Omit<Asked, "from" | "to" | "title" | "onAway">,
): Promise<Not | undefined> {
  const path = pathOf("screens", id);
  const answer = await ask(path).catch(() => undefined);
  if (isAway(answer)) return { code: GONE, say: NOT_THERE };
  if (!answer.ok) return { code: "refused", say: "It can't be read." };
  const copied = (await answer.json()) as Screen;
  // It was saved, and only the answer was lost.
  const isWorn = theme === undefined || copied.theme === theme;
  if (isWorn && lies(copied) === lies(before.screen)) return undefined;
  // It can have been changed elsewhere a moment ago.
  const found =
    lies(copied) === lies(screen) ? { screen: lying(copied, before.screen) } : arrange(copied, size, widgets);
  if ("why" in found) return { code: "refused", say: found.why };
  const headers = { "content-type": "application/json", "If-Match": answer.headers.get("etag") ?? "" };
  return whyNot(
    ask(path, { method: "PUT", headers, body: JSON.stringify(theme ? { ...found.screen, theme } : found.screen) }),
  );
}

/** Cells about as wide as a display is: 12 side by side, and 6 on one that stands. */
function gridFor({ width, height }: Size): Screen["grid"] {
  const columns = width > height ? 12 : 6;
  const rows = 2 * Math.round((columns * height * 16) / (width * 9 * 2));
  return { columns, rows: Math.min(96, Math.max(2, rows)), gap: 8, pad: 8 };
}

const empty = (title: string, size: Size, theme = "sidegrid/classic"): Screen => ({
  format: 1,
  title,
  size,
  grid: gridFor(size),
  theme,
  pages: [{ id: "main", title: "Main", icon: "home", cards: [] }],
});

/** An empty one of this size. Why there is none, or undefined: it is there. */
async function makeEmpty({
  to,
  title,
  size,
  theme,
  onAway,
}: Pick<Asked, "to" | "title" | "size" | "theme" | "onAway">) {
  const headers = { "content-type": "application/json", "If-None-Match": "*" };
  const not = await whyNot(
    ask(pathOf("screens", to), { method: "PUT", headers, body: JSON.stringify(empty(title, size, theme)) }),
  );
  if (not?.code !== GONE) return not?.say;
  onAway();
  // It can be there although no answer came. Then it is done, and a second one would be too many.
  return (await versionWhenBack("screens", to)) === undefined ? "The server didn't get it. Try again." : undefined;
}

/** One to start with, by its name. */
export interface Start {
  name: string;
  doc: Screen;
  /** Whose it is, in words. Left out where all are Sidegrid's. */
  whose?: string;
}

interface New extends Pick<Asked, "title" | "size" | "widgets" | "theme" | "onAway"> {
  /** Left out: an empty one. */
  start?: Start;
  /** The ids there are. */
  taken: Iterable<string>;
}

/** Makes a new one of this size, under a name of its own. Its id, or why there is none. */
export async function makeNew({ start, taken, ...asked }: New): Promise<{ id: string } | { why: string }> {
  const { title, size, widgets } = asked;
  const found = start && arrange(start.doc, size, widgets);
  if (found && "why" in found) return found;
  const id = idFor(title, new Set([...taken, ...onTheirWay]), "screen");
  onTheirWay.add(id);
  const not = await (start && found
    ? make({ ...asked, from: start.name, to: id, screen: start.doc, found })
    : makeEmpty({ ...asked, to: id })
  ).finally(() => onTheirWay.delete(id));
  return not ? { why: not } : { id };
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

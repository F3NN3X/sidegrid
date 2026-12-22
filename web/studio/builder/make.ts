// The first save of a widget that is somebody else's: a copy of it that is the user's own, with what was changed, on the card they came from.
import type { Screen, Widget } from "../../formats/types.ts";
import type { Around } from "../draw/around.ts";
import type { Change, Doc, State } from "../files/document.ts";
import { idOf, makeOwn } from "../files/own.ts";
import { troubleOf } from "../files/trouble.ts";
import { files } from "../files/use.ts";
import { MINE } from "../files/whole.ts";

/** The card that the user came from. */
export interface From {
  screen: string;
  card: string;
  /** What its page is called. */
  page: string;
}

/** Undefined: they came from none, or it shows something else by now. */
export function cardFrom(around: Around, widget: string, from: { screen?: string; card?: string }): From | undefined {
  const { screen, card } = from;
  if (screen === undefined || card === undefined) return undefined;
  const page = around.screens
    .get(MINE + screen)
    ?.doc?.pages.find(({ cards }) => cards.some((one) => one.id === card && one.widget === widget));
  return page && { screen, card, page: page.title };
}

const shows = (screen: Screen | undefined, id: string, widget: string) =>
  screen?.pages.some(({ cards }) => cards.some((card) => card.id === id && card.widget === widget)) === true;

/** The card shows this widget from now on, unless somebody gave it another one meanwhile. */
const onCard =
  (id: string, from: string, to: string): Change<Screen> =>
  (screen) => {
    if (!shows(screen, id, from)) return undefined;
    const pages = screen.pages.map((page) => ({
      ...page,
      cards: page.cards.map((card) => (card.id === id && card.widget === from ? { ...card, widget: to } : card)),
    }));
    return { ...screen, pages: pages as Screen["pages"] };
  };

/** How it stands once the server has said something: read, saved or refused. While it can't, it is waited for. */
function settled<T extends object>(file: Doc<T>, onAway: () => void): Promise<State<T>> {
  return new Promise((done) => {
    let stop = () => {};
    const look = () => {
      const now = file.state();
      if (now.is === "gone" || now.is === "waiting") return onAway();
      if (now.is === "reading" || now.is === "saving") return;
      done(now);
      // It can be there at once, before anybody knows how to stop.
      queueMicrotask(() => stop());
    };
    stop = file.listen(look);
    look();
  });
}

/** Changes the file as the server has it, and not as it was held here since it was last looked at. How it stands then. */
async function changed<T extends object>(file: Doc<T>, change: Change<T>, onAway: () => void): Promise<State<T>> {
  // It is only read again while somebody listens.
  const stop = file.listen(() => {});
  try {
    await file.flush();
    const read = await settled(file, onAway);
    if (!read.doc) return read;
    file.change(change);
    return await settled(file, onAway);
  } finally {
    stop();
  }
}

interface Asked {
  from: string;
  title: string;
  /** All that was changed. It calls `onLost` when something of it has no place any more. */
  whole: (widget: Widget, onLost?: () => void) => Widget;
  card: From | undefined;
  around: Around;
  /** The server went away meanwhile. The answer comes when it is back. */
  onAway: () => void;
}

/** `trouble`: it is there, and what of it isn't as the user wanted it. */
export type Made = { name: string; trouble?: string } | { why: string };

export async function make({ from, title, whole, card, around, onAway }: Asked): Promise<Made> {
  const made = await makeOwn(from, title, around, onAway);
  if ("why" in made) return made;
  const { name } = made;
  const id = idOf(name);
  // The name was free, so what is still held here under it, for its steps back, is of one that was deleted.
  files.told("widgets", id);
  let isLost = false;
  const all: Change<Widget> = (widget) => {
    isLost = false;
    const next = whole(widget, () => {
      isLost = true;
    });
    return { ...next, title };
  };
  const now = await changed(files.open("widgets", id), all, onAway);
  if (now.is === "missing") return { why: "It was deleted again somewhere else." };
  const trouble = [
    troubleOf(now),
    isLost && "Something you changed isn't in it: the widget it was made from is another one by now.",
  ];
  if (card) {
    const screen = await changed(files.open("screens", card.screen), onCard(card.card, from, name), onAway);
    const isShown = troubleOf(screen) === undefined && shows(screen.doc, card.card, name);
    trouble.push(!isShown && `The card on ${card.page} still shows the one before.`);
  }
  return { name, trouble: trouble.filter(Boolean).join(" ") || undefined };
}

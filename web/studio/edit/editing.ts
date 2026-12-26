import type { Drawn } from "../../engine/source.ts";
import type { Card, Page, Pinned, Screen, WireFinding } from "../../formats/types.ts";
import type { Around } from "../draw/around.ts";
import { titleIn } from "../draw/arrange/notes.tsx";
import type { Doc, State } from "../files/document.ts";
import { isCardOn, railTitle } from "./pinned/items.ts";

/** What is being edited: every part of Edit is given this. Another object only when something of it is another. */
export interface Editing {
  /** Of `mine/desk` it is `desk`. */
  id: string;
  /** Its document: `change` is seen at once, saved by itself, and can be undone. A change finds its place by id. */
  file: Doc<Screen>;
  /** How it stands: saved, on its way, or not. */
  is: State<Screen>["is"];
  /** As it is here, saved or not. */
  screen: Screen;
  /** The page that is shown. */
  page: Page;
  /** It is about what is pinned, and the page lies behind that. */
  isLayer: boolean;
  /** To what is pinned, or back to the page, with these chosen. */
  toLayer: (isLayer: boolean, cards?: readonly string[]) => void;
  /** What can be chosen: the page's cards, or everything that is pinned (pinned/items.ts). */
  cards: readonly Card[];
  /** The card on it that is chosen. Undefined: none is, or several are. */
  chosen: Card | undefined;
  /** All that are chosen. None: it is about the page. */
  picked: readonly Card[];
  /** On the rail that is chosen, the one thing that is changed: what its spot is called (engine/grid/rail.ts), or ALL_PAGES. */
  part: string | undefined;
  /** To this one of what is pinned, also from the page, and when that is a rail to one thing on it. */
  toPart: (item: string, part?: string) => void;
  choose: (card: string | undefined) => void;
  /** Chooses these, and no others. */
  pick: (cards: readonly string[]) => void;
  /** Goes to another page. */
  show: (page: string) => void;
  /** As it is drawn: with its widgets by name, and what is known of the values. */
  drawn: Drawn;
  /** Every widget and theme there is, and the commands. */
  around: Around;
  /** What the checker said of it when it was last sent. */
  findings: WireFinding[];
  /** The screen as it was sent then. A finding says its place by number, and only in this one is that the right one. */
  checked: Screen;
}

/** The name people see on a card. */
export const titleOf = (card: Card, { drawn, screen }: Pick<Editing, "drawn" | "screen">): string => {
  const { name, rail } = card as unknown as Pinned;
  return name || (rail ? railTitle(card as unknown as Pinned, screen) : titleIn(drawn.own.widgets, card));
};

/** What of it is seen on the canvas: not what is hidden, or pinned to other pages only. */
export const shownOn = ({ isLayer, page }: Pick<Editing, "isLayer" | "page">, cards: readonly Card[]) =>
  cards.filter((card) => !card.off && (!isLayer || isCardOn(card, page.id)));

/** What the checker found wrong with each of the cards that can be chosen. It counts in the screen as it was sent, and here it goes by id. */
export function wrongOn({ checked, isLayer, findings }: Editing): { id: string; problem: string; fix: string }[] {
  return findings.flatMap(({ level, at, problem, fix }) => {
    if (level !== "error") return [];
    const [, page, card] = /^pages\[(\d+)\]\.cards\[(\d+)\]/.exec(at) ?? [];
    const [, pinned] = /^pinned\[(\d+)\]/.exec(at) ?? [];
    const own = isLayer ? checked.pinned?.[Number(pinned)] : checked.pages[Number(page)]?.cards[Number(card)];
    return own ? [{ id: own.id, problem, fix }] : [];
  });
}

/** What is done something with, in words: the name of one, or how many there are. */
export const nameOfAll = (cards: readonly Card[], edit: Pick<Editing, "drawn" | "screen">) =>
  cards.length === 1 && cards[0] ? titleOf(cards[0], edit) : `${cards.length} widgets`;

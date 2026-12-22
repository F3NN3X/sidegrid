import type { Drawn } from "../../engine/source.ts";
import type { Card, Page, Screen, WireFinding } from "../../formats/types.ts";
import type { Around } from "../draw/around.ts";
import type { Doc, State } from "../files/document.ts";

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
  /** The card on it that is chosen. Undefined: none is, or several are. */
  chosen: Card | undefined;
  /** All that are chosen. None: it is about the page. */
  picked: readonly Card[];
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
export function titleOf(card: Card, { drawn }: Pick<Editing, "drawn">): string {
  const widget = drawn.own.widgets[card.widget] as { title?: string } | undefined;
  return card.title || widget?.title || card.widget;
}

/** What is done something with, in words: the name of one, or how many there are. */
export const nameOfAll = (cards: readonly Card[], edit: Pick<Editing, "drawn">) =>
  cards.length === 1 && cards[0] ? titleOf(cards[0], edit) : `${cards.length} widgets`;

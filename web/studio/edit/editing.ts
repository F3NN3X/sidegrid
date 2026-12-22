import type { Drawn } from "../../engine/source.ts";
import type { Card, Page, Screen, WireFinding } from "../../formats/types.ts";
import type { Around } from "../draw/around.ts";
import type { Doc } from "../files/document.ts";

/** What is being edited: every part of Edit is given this. Another object only when something of it is another. */
export interface Editing {
  /** Of `mine/desk` it is `desk`. */
  id: string;
  /** Its document: `change` is seen at once, saved by itself, and can be undone. A change finds its place by id. */
  file: Doc<Screen>;
  /** As it is here, saved or not. */
  screen: Screen;
  /** The page that is shown. */
  page: Page;
  /** The card on it that is chosen. Undefined: none is, so it is about the page. */
  chosen: Card | undefined;
  choose: (card: string | undefined) => void;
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

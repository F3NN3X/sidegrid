import type { Card, Widget } from "../../../formats/types.ts";
import { Note } from "../../../ui/note.tsx";
import type { Arranged } from "./arrange.ts";

interface Props {
  found: Arranged;
  /** Those that are known, by name. */
  widgets: Readonly<Record<string, unknown>>;
}

/** What a card is called: by its own title, or by its widget's. */
export const titleIn = (widgets: Props["widgets"], card: Card): string =>
  card.title ||
  (widgets[card.widget] as Partial<Widget> | undefined)?.title ||
  // The rest is the name of its file, which nobody has read.
  (card.widget.startsWith("mine/") ? "A widget of yours" : card.widget);

/** What somebody should know of a screen in another size before it is made. */
export const ArrangeNotes = ({ found: { split, small }, widgets }: Props) => (
  <>
    {split.map(({ title, pages }, i) => (
      // biome-ignore lint/suspicious/noArrayIndexKey: two pages can have the same title, and the list is made as a whole.
      <Note key={i}>{`${title} has no room for all of its widgets in this size, so it is ${pages} pages.`}</Note>
    ))}
    {small.length > 0 && (
      <Note kind="alert">
        {`This size is too small for ${small.map((card) => titleIn(widgets, card)).join(", ")}, even on a page alone.`}
      </Note>
    )}
  </>
);

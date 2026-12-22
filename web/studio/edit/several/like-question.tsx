import { useState } from "react";
import type { Card, Page } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { Dialog } from "../../../ui/dialog.tsx";
import { Tick } from "../../../ui/switch.tsx";
import { type Editing, titleOf } from "../editing.ts";
import { run } from "./commands.ts";
import { makeLike } from "./like.ts";
import styles from "./like-question.module.css";

/** The other cards of the same widget, on every page. None when the widget isn't there: nobody knows its settings then. */
export function othersLike({ screen, around }: Editing, card: Card): { page: Page; card: Card }[] {
  if (!around.widgets.get(card.widget)?.doc) return [];
  return screen.pages.flatMap((page) =>
    page.cards.filter(({ id, widget }) => id !== card.id && widget === card.widget).map((card) => ({ page, card })),
  );
}

/** Asks which cards get the settings and the look of this one, and whether what it shows goes with them. */
export function LikeQuestion({ edit, card, onClose }: { edit: Editing; card: Card; onClose: () => void }) {
  const all = othersLike(edit, card);
  const [chosen, setChosen] = useState<readonly string[]>(all.length === 1 && all[0] ? [all[0].card.id] : []);
  const [hasContent, setContent] = useState(false);
  const ids = all.map((one) => one.card.id).filter((id) => chosen.includes(id));
  const widget = edit.around.widgets.get(card.widget)?.doc;
  const title = titleOf(card, edit);
  const copy = () => {
    if (!widget) return;
    const look = ids.length === 1 ? "1 widget looks" : `${ids.length} widgets look`;
    run(
      edit,
      makeLike(card.id, ids, widget, hasContent),
      `${look} like ${title} now. Ctrl+Z takes it back.`,
      `Nothing was different from ${title}, so nothing was changed.`,
    );
    onClose();
  };
  const isWhole = ids.length === all.length;
  return (
    <Dialog
      title={`Copy the settings and look of ${title}`}
      onClose={onClose}
      foot={
        <>
          <Button onClick={onClose}>Cancel</Button>
          <Button kind="main" disabled={ids.length === 0} onClick={copy}>
            Copy
          </Button>
        </>
      }
    >
      <fieldset className={styles.all}>
        <legend>To</legend>
        {all.length > 2 && (
          <Tick checked={isWhole} onChange={() => setChosen(isWhole ? [] : all.map((one) => one.card.id))}>
            All {all.length}
          </Tick>
        )}
        {all.map(({ page, card: one }) => (
          <Tick
            key={one.id}
            checked={chosen.includes(one.id)}
            onChange={({ target }) =>
              setChosen((now) => (target.checked ? [...now, one.id] : now.filter((id) => id !== one.id)))
            }
          >
            <span className={styles.name}>
              {titleOf(one, edit)}
              <small>
                {`${page.title}, ${one.at[2]} × ${one.at[3]} cells`}
                {one.off && ", hidden"}
              </small>
            </span>
          </Tick>
        ))}
      </fieldset>
      <Tick checked={hasContent} onChange={({ target }) => setContent(target.checked)}>
        <span className={styles.name}>
          What it shows, too
          <small>Its values, lists, names, icons and connection. Otherwise each keeps its own.</small>
        </span>
      </Tick>
    </Dialog>
  );
}

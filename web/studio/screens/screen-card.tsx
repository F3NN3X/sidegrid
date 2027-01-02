import type { PointerEvent } from "react";
import type { Screen } from "../../formats/types.ts";
import { Button } from "../../ui/button.tsx";
import { MenuButton, type MenuItem } from "../../ui/menu.tsx";
import { Picture } from "../draw/picture.tsx";
import type { Own } from "../files/deleted-screens.ts";
import { target } from "./carry.tsx";
import styles from "./screen-card.module.css";
import { MINE } from "./server.ts";

/** Its size and how much is in it. */
export const sizeOf = ({ size, pages }: Screen) =>
  `${size.width} × ${size.height} · ${pages.length === 1 ? "1 page" : `${pages.length} pages`}`;

interface Props {
  own: Own;
  /** The names of the displays that show it now. */
  shownOn: string[];
  on: boolean;
  isOver: boolean;
  items: MenuItem[];
  onChoose: () => void;
  onOpen: () => void;
  onTake: (event: PointerEvent<HTMLElement>) => void;
}

/** One of the user's screens, to choose, to open, and to drag onto a display. */
export function ScreenCard({ own, shownOn, on, isOver, items, onChoose, onOpen, onTake }: Props) {
  const { id, title, doc } = own;
  const shows = shownOn.length > 0 ? `On ${shownOn.join(", ")}` : "Not on a display";
  return (
    <article
      className={styles.card}
      aria-label={title}
      data-on={on || undefined}
      data-over={isOver || undefined}
      {...target("screen", id)}
    >
      <button
        type="button"
        className={styles.face}
        aria-label={`${title}, settings`}
        onClick={onChoose}
        onDoubleClick={onOpen}
        onPointerDown={onTake}
      >
        {doc ? (
          <Picture className={styles.glass} name={`${MINE}${id}`} screen={doc} />
        ) : (
          <span className={styles.glass}>Can't be read</span>
        )}
      </button>
      <div className={styles.under}>
        <b data-tip={title}>{title}</b>
        {doc && <small>{sizeOf(doc)}</small>}
        <small data-tip={shownOn.length > 0 ? shows : undefined}>{shows}</small>
      </div>
      <Button kind="bare" icon="edit" tip={`Edit ${title}`} className={styles.edit} onClick={onOpen} />
      <MenuButton
        kind="bare"
        icon="more"
        tip={`More options for ${title}`}
        label={`More options for ${title}`}
        items={items}
      />
    </article>
  );
}

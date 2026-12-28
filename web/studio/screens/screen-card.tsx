import type { PointerEvent } from "react";
import type { Screen } from "../../formats/types.ts";
import { MenuButton, type MenuItem } from "../../ui/menu.tsx";
import { Picture } from "../draw/picture.tsx";
import type { Own } from "../files/deleted-screens.ts";
import styles from "./cards.module.css";
import { target } from "./carry.tsx";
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
        <div className={styles.title}>
          <b data-tip={title}>{title}</b>
        </div>
        {doc && <span className={styles.about}>{sizeOf(doc)}</span>}
        <span className={styles.about}>{shownOn.length > 0 ? `On ${shownOn.join(", ")}` : "Not on a display"}</span>
      </div>
      <MenuButton
        kind="bare"
        icon="down"
        tip={`More options for ${title}`}
        label={`More options for ${title}`}
        items={items}
        className={styles.more}
      />
    </article>
  );
}

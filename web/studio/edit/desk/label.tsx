import type { Box } from "../../../engine/grid/place.ts";
import type { Card } from "../../../formats/types.ts";
import { Icon } from "../../../ui/icon.tsx";
import { type Editing, titleOf } from "../editing.ts";
import styles from "./label.module.css";

interface Props {
  edit: Editing;
  card: Card;
  box: Box;
  onCopy: () => void;
  onRemove: () => void;
}

const px = (length: number) => `calc(${length}px * var(--k))`;

/**
 * What is chosen, its size in cells, and what is done with it most. Over the card and from its left edge on, or in its top when there is no
 * room over it. It gives way so that it never ends beside the screen, and stays in view however the screen is zoomed and moved.
 */
export function Label({ edit, card, box, onCopy, onRemove }: Props) {
  const left = px(box.left);
  // 100 % is its own width here.
  const inScreen = `max(0px, min(${left}, ${px(edit.screen.size.width)} - 100%))`;
  const inView = `max(var(--from), min(${inScreen}, var(--to) - 100%))`;
  return (
    <div
      data-label
      className={styles.label}
      style={{
        left,
        translate: `calc(${inView} - ${left})`,
        top: `max(var(--free), min(${px(box.top)} - 40px, var(--low)))`,
      }}
    >
      <b>{titleOf(card, edit)}</b>
      <span>{`${card.at[2]} × ${card.at[3]}`}</span>
      <button type="button" aria-label="Duplicate" data-tip="Duplicate" onClick={onCopy}>
        <Icon name="copy" />
      </button>
      <button type="button" aria-label="Remove" data-tip="Remove (Del)" onClick={onRemove}>
        <Icon name="trash" />
      </button>
    </div>
  );
}

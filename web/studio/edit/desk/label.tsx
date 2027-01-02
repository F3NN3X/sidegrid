import type { Box } from "../../../engine/grid/place.ts";
import { Icon } from "../../../ui/icon.tsx";
import { keysOf } from "../../frame/keys/list.ts";
import type { Editing } from "../editing.ts";
import styles from "./label.module.css";

interface Props {
  edit: Editing;
  title: string;
  /** Such as its size. */
  about: string;
  /** Round the card, or round all that are chosen. */
  box: Box;
  onCopy: () => void;
  /** Undefined: it is locked. Then it can be unlocked instead. */
  onRemove?: () => void;
  onUnlock: () => void;
  /** Opens what else can be done, beside this button. */
  onMore: (by: Element) => void;
}

const px = (length: number) => `calc(${length}px * var(--k))`;

/**
 * What is chosen, its size in cells or how many they are, and what is done with it most. Over the card and from its left edge on, or in its top when there is no
 * room over it. It gives way so that it never ends beside the screen, and stays in view however the screen is zoomed and moved.
 */
export function Label({ edit, title, about, box, onCopy, onRemove, onUnlock, onMore }: Props) {
  const left = px(box.left);
  // 100 % is its own width here.
  const inScreen = `max(0px, min(${left}, ${px(edit.screen.size.width)} - 100%))`;
  const inView = `max(var(--label-from), min(${inScreen}, var(--label-to) - 100%))`;
  return (
    <div
      data-label
      className={styles.label}
      style={{
        left,
        translate: `calc(${inView} - ${left})`,
        top: `max(var(--label-top), min(${px(box.top)} - 40px, var(--label-low)))`,
      }}
    >
      <b>{title}</b>
      <span>{about}</span>
      <button type="button" aria-label="Duplicate" data-tip={`Duplicate (${keysOf("duplicate")})`} onClick={onCopy}>
        <Icon name="copy" />
      </button>
      {onRemove ? (
        <button type="button" aria-label="Remove" data-tip={`Remove (${keysOf("remove")})`} onClick={onRemove}>
          <Icon name="trash" />
        </button>
      ) : (
        <button type="button" aria-label="Unlock" data-tip={`Unlock (${keysOf("lock")})`} onClick={onUnlock}>
          <Icon name="unlock" />
        </button>
      )}
      <button
        type="button"
        aria-label="More"
        aria-haspopup="menu"
        data-tip="More"
        onClick={(event) => onMore(event.currentTarget)}
      >
        <Icon name="more" />
      </button>
    </div>
  );
}

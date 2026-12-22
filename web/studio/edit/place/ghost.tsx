import type { PointerEvent } from "react";
import type { Box } from "../../../engine/grid/place.ts";
import type { DeskApi } from "../desk/api.ts";
import styles from "./ghost.module.css";
import type { Side } from "./rules.ts";
import { useShown } from "./shown.ts";

const px = (length: number) => `calc(${length}px * var(--k))`;
const styleOf = ({ left, top, width, height }: Box) => ({
  left: px(left),
  top: px(top),
  width: px(width),
  height: px(height),
});

/** Where what is dragged would go, what that does, and where the others would lie then. */
export function Ghost({ boxOf }: Pick<DeskApi, "boxOf">) {
  const shown = useShown();
  if (!shown) return null;
  const { at, others, words, is } = shown;
  const box = boxOf(at);
  const [middle, top] = [px(box.left + box.width / 2), px(box.top + box.height / 2)];
  return (
    <>
      {others.map((other) => (
        <div key={other.id} className={styles.other} style={styleOf(boxOf(other.at))} />
      ))}
      <div data-ghost className={is ? `${styles.ghost} ${styles[is]}` : styles.ghost} style={styleOf(box)} />
      {words && (
        <p
          className={is ? `${styles.words} ${styles[is]}` : styles.words}
          // In its middle, and in view also when it is at the edge of the window. 100 % is its own width here.
          style={{
            left: 0,
            top,
            translate: `max(var(--from), min(${middle} - 50%, var(--to) - 100%)) -50%`,
          }}
        >
          {words}
        </p>
      )}
    </>
  );
}

const SIDES: Side[] = ["left", "right", "above", "below"];

/** The edges of the chosen card, to pull. Tab goes past them. */
export function Edges({ box, onPull }: { box: Box; onPull: (side: Side, event: PointerEvent) => void }) {
  return (
    <div className={styles.edges} style={styleOf(box)}>
      {SIDES.map((side) => (
        // biome-ignore lint/a11y/noStaticElementInteractions: the keys pull the edges on the card itself.
        <span
          key={side}
          data-edge={side}
          className={`${styles.edge} ${styles[side]}`}
          // The card keeps the focus.
          onMouseDown={(event) => event.preventDefault()}
          onPointerDown={(event) => event.button === 0 && onPull(side, event)}
        />
      ))}
    </div>
  );
}

/** Round a card that can't show anything as small as it is. The page itself says it in words. */
export const TooSmall = ({ box }: { box: Box }) => <div className={styles.small} style={styleOf(box)} />;

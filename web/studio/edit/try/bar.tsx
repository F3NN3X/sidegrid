import { type MouseEvent, type RefObject, useRef, useState } from "react";
import { Button } from "../../../ui/button.tsx";
import { Icon } from "../../../ui/icon.tsx";
import { MenuButton, type MenuItem } from "../../../ui/menu.tsx";
import type { Editing } from "../editing.ts";
import { ArrangeQuestion } from "../shapes/dialog.tsx";
import { sizeOf, useShapes } from "../shapes/sizes.tsx";
import { wordsOf } from "../shapes/too-small.tsx";
import styles from "./bar.module.css";
import type { Looked } from "./looked.ts";
import { TRYING, titleOf } from "./trying.ts";

/** The two menu buttons in the bar. */
interface Menus {
  values: RefObject<HTMLButtonElement | null>;
  size: RefObject<HTMLButtonElement | null>;
}
export function useMenus(): Menus {
  const [values, size] = [useRef<HTMLButtonElement>(null), useRef<HTMLButtonElement>(null)];
  return { values, size };
}

/** In the bar under the canvas: what the screen is drawn with, and in which size. */
export function TryButtons({ edit, looked, menus }: { edit: Editing; looked: Looked; menus: Menus }) {
  const { trying, onTrying, shape, onShape } = looked;
  const { items, look, dialog } = useShapes(edit, shape, onShape);
  const values = TRYING.map(
    ({ value, title }): MenuItem => ({ id: value, title, on: value === trying, onChoose: () => onTrying(value) }),
  );
  return (
    // The bar leaves the focus where it was. A menu gives it back to its button, or the canvas would have it.
    // biome-ignore lint/a11y/noStaticElementInteractions: nothing is done with it here.
    <div className={styles.buttons} onMouseDown={(event) => event.stopPropagation()}>
      <MenuButton
        ref={menus.values}
        kind="bare"
        icon="sources"
        tip="Try it with other values"
        label="Values to try it with"
        aria-pressed={trying !== "now"}
        items={values}
      />
      <MenuButton
        ref={menus.size}
        kind="bare"
        icon="monitor"
        tip="Look at it in another size"
        label="Size to look at it in"
        aria-pressed={shape !== undefined}
        onPointerEnter={look}
        onFocus={look}
        items={items}
      />
      {dialog}
    </div>
  );
}

/** How many lines there are over the bar. */
export const linesOf = ({ trying, shape }: Looked) => Number(trying !== "now") + Number(shape !== undefined);

interface LinesProps {
  edit: Editing;
  looked: Looked;
  small: ReadonlySet<string>;
  menus: Menus;
}

/** Over that bar, as long as the screen isn't seen as it is: what is other about it, and the way back. */
export function TryLines({ edit, looked, small, menus }: LinesProps) {
  const { trying, onTrying, shape, onShape } = looked;
  /** The button goes with its line. By keyboard the focus goes on to the menu that does the same. */
  const goesTo = (menu: Menus["size"], { detail }: MouseEvent) => detail === 0 && menu.current?.focus();
  const [isAsked, setAsked] = useState(false);
  const tooSmall = shape && wordsOf(edit, shape, small);
  return (
    <>
      {linesOf(looked) > 0 && (
        <div className={styles.lines} role="status">
          {trying !== "now" && (
            <div className={styles.line}>
              <Icon name="sources" />
              <span>
                <b>{titleOf(trying)}</b> · made up, only in this window
              </span>
              <Button
                kind="bare"
                onClick={(event) => {
                  goesTo(menus.values, event);
                  onTrying("now");
                }}
              >
                Values of now
              </Button>
            </div>
          )}
          {shape && (
            <div className={styles.line}>
              <Icon name="monitor" />
              <span data-tip={tooSmall}>
                <b>{sizeOf(shape)}</b> · {tooSmall ?? "every widget has room enough"}
              </span>
              <Button onClick={() => setAsked(true)}>Arrange for this size…</Button>
              <Button
                kind="bare"
                onClick={(event) => {
                  goesTo(menus.size, event);
                  onShape(undefined);
                }}
              >
                Its own size
              </Button>
            </div>
          )}
        </div>
      )}
      {isAsked && shape && <ArrangeQuestion edit={edit} size={shape} onClose={() => setAsked(false)} />}
    </>
  );
}

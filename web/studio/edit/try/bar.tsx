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

interface ButtonsProps {
  edit: Editing;
  looked: Looked;
  menus: Menus;
  /** There is only room for one, which has what both have. */
  isOne: boolean;
}

/** In the bar under the canvas: what the screen is drawn with, and in which size. */
export function TryButtons({ edit, looked, menus, isOne }: ButtonsProps) {
  const { trying, onTrying, shape, onShape } = looked;
  const { items, dialog } = useShapes(edit, shape, onShape);
  const values = TRYING.map(
    ({ value, title }): MenuItem => ({ id: value, title, on: value === trying, onChoose: () => onTrying(value) }),
  );
  return (
    // The bar leaves the focus where it was. A menu gives it back to its button, or the canvas would have it.
    // biome-ignore lint/a11y/noStaticElementInteractions: nothing is done with it here.
    <div className={styles.buttons} onMouseDown={(event) => event.stopPropagation()}>
      {isOne ? (
        <MenuButton
          ref={(button) => {
            menus.values.current = button;
            menus.size.current = button;
          }}
          kind="bare"
          icon="monitor"
          tip="Preview other data or another size"
          label="Preview data and size"
          aria-pressed={trying !== "now" || shape !== undefined}
          items={[...values, "line", ...items]}
        />
      ) : (
        <>
          <MenuButton
            ref={menus.values}
            kind="bare"
            icon="sources"
            tip="Preview with other data"
            label="Preview data"
            aria-pressed={trying !== "now"}
            items={values}
          />
          <MenuButton
            ref={menus.size}
            kind="bare"
            icon="monitor"
            tip="Preview another size"
            label="Preview size"
            aria-pressed={shape !== undefined}
            items={items}
          />
        </>
      )}
      {dialog}
    </div>
  );
}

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
      {(trying !== "now" || shape) && (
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
                Live data
              </Button>
            </div>
          )}
          {shape && (
            <div className={styles.line}>
              <Icon name="monitor" />
              <span data-tip={tooSmall}>
                <b>{sizeOf(shape)}</b> · {tooSmall ?? "all widgets fit"}
              </span>
              <Button onClick={() => setAsked(true)}>Create copy at this size…</Button>
              <Button
                kind="bare"
                onClick={(event) => {
                  goesTo(menus.size, event);
                  onShape(undefined);
                }}
              >
                Original size
              </Button>
            </div>
          )}
        </div>
      )}
      {isAsked && shape && <ArrangeQuestion edit={edit} size={shape} onClose={() => setAsked(false)} />}
    </>
  );
}

import { type KeyboardEvent, useEffect, useRef, useState } from "react";
import { Button, type ButtonProps } from "./button.tsx";
import { Icon, type IconName } from "./icon.tsx";
import styles from "./menu.module.css";
import { type Place, Pop } from "./pop.tsx";

export type MenuItem =
  | {
      /** Tells it from the others: two can have the same title. */
      id: string;
      title: string;
      icon?: IconName;
      /** The shortcut that does the same. */
      keys?: string;
      /** It is the one of several that is on. */
      on?: boolean;
      off?: boolean;
      /** Something goes for good. */
      bad?: boolean;
      onChoose: () => void;
    }
  | "line";

interface Props {
  label: string;
  by: Element | Place;
  side?: "below" | "right";
  items: readonly MenuItem[];
  onClose: () => void;
}

/**
 * The rows as they were when it opened, each as it is now. What came later would move the others away from under a finger that is on its way:
 * the press goes to another row then, or beside the menu, and closes it. One that is gone stays, and can't be chosen.
 */
function useRows(by: Element | Place, items: readonly MenuItem[]): readonly MenuItem[] {
  const [opened, setOpened] = useState({ by, items });
  if (opened.by !== by) setOpened({ by, items });
  const { items: first } = opened.by === by ? opened : { items };
  return first.map((was) => {
    if (was === "line") return was;
    return items.find((now) => now !== "line" && now.id === was.id) ?? { ...was, off: true };
  });
}

/** What can be done with something, as a list that opens beside it. */
export function Menu({ label, by, side, items, onClose }: Props) {
  const rows = useRows(by, items);
  const list = useRef<HTMLDivElement>(null);
  const buttons = () => [...(list.current?.querySelectorAll<HTMLButtonElement>("button:enabled") ?? [])];
  const pop = () => list.current?.closest<HTMLElement>("[popover]");
  // Each time it opens: asked for somewhere else, it is the same menu in another place.
  // biome-ignore lint/correctness/useExhaustiveDependencies: another place is what it waits for.
  useEffect(() => list.current?.querySelector<HTMLButtonElement>("button:enabled")?.focus(), [by]);
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key === "Tab") return pop()?.hidePopover();
    const all = buttons();
    const at = all.indexOf(document.activeElement as HTMLButtonElement);
    const to = { ArrowDown: at + 1, ArrowUp: at - 1, Home: 0, End: -1 }[event.key];
    if (to === undefined) return;
    event.preventDefault();
    all[(to + all.length) % all.length]?.focus();
  };
  return (
    <Pop by={by} side={side} onClose={onClose}>
      <div ref={list} role="menu" aria-label={label} className={styles.menu} onKeyDown={onKeyDown}>
        {rows.map((item, i) =>
          item === "line" ? (
            // biome-ignore lint/suspicious/noArrayIndexKey: a line has no name, and the list stays as it is while it is open.
            <hr key={i} />
          ) : (
            // biome-ignore lint/a11y/useAriaPropsSupportedByRole: it has aria-checked only as a menuitemradio.
            <button
              key={item.id}
              type="button"
              role={item.on === undefined ? "menuitem" : "menuitemradio"}
              aria-checked={item.on}
              className={item.bad ? styles.bad : undefined}
              disabled={item.off}
              // Not when it is entered: that happens too when the menu opens under a mouse that lies still, and the keys would go there.
              onPointerMove={(event) => event.currentTarget.focus()}
              onClick={() => {
                // First the focus goes back to where it was: what is chosen may move it on.
                pop()?.hidePopover();
                item.onChoose();
              }}
            >
              {item.icon ? (
                <Icon name={item.icon} />
              ) : (
                item.on !== undefined && <i>{item.on && <Icon name="check" />}</i>
              )}
              <span>{item.title}</span>
              {item.keys && <kbd>{item.keys}</kbd>}
            </button>
          ),
        )}
      </div>
    </Pop>
  );
}

/** A button that opens a menu. */
export function MenuButton({ items, label, ...rest }: ButtonProps & { items: readonly MenuItem[]; label: string }) {
  const [by, setBy] = useState<Element>();
  /** Whether it was open when it was pressed: the press has closed it by then. */
  const was = useRef(false);
  return (
    <>
      <Button
        {...rest}
        aria-haspopup="menu"
        aria-expanded={by !== undefined}
        onPointerDown={() => {
          was.current = by !== undefined;
        }}
        onClick={(event) => {
          if (!was.current) setBy(event.currentTarget);
          was.current = false;
        }}
      />
      {by && <Menu label={label} by={by} items={items} onClose={() => setBy(undefined)} />}
    </>
  );
}

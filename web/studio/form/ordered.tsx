import { type ReactNode, useLayoutEffect, useRef, useState } from "react";
import { Button } from "../../ui/button.tsx";
import { Icon } from "../../ui/icon.tsx";
import styles from "./ordered.module.css";
import { follow, type ListChange, moveItem, removeItem } from "./settings.ts";

interface Props {
  label: string;
  items: readonly unknown[];
  /** What it is called, what else tells it from the others, a small picture of it, and what it is found by. */
  say: (item: unknown, at: number) => { title: string; about?: string; sign?: ReactNode; id?: string };
  /** What each is known by. Left out: they have no name, and are followed by what is in them. */
  nameOf?: (item: unknown) => string;
  /** Whether one can have become the other by a change to it. Left out: when only one field of it is another. */
  isChanged?: (before: unknown, now: unknown) => boolean;
  /** So many of them have to stay. */
  least?: number;
  /** What a press on one opens under it, one at a time. */
  inside?: (item: unknown, at: number) => ReactNode;
  /** What a press on one does, when it isn't opened here. Those it is no question of give false. */
  onOpen?: (item: unknown) => void;
  opens?: (item: unknown) => boolean;
  /** What is always there under one. */
  under?: (item: unknown) => ReactNode;
  /** More buttons for each, before those that move it. */
  more?: (item: unknown) => ReactNode;
  /** They can be moved, and none can be taken away. */
  areKept?: boolean;
  /** What taking one away is called, when that isn't removing it. */
  away?: string;
  /** Left out: their order isn't the user's, and none can be taken away. */
  onChange?: (change: ListChange) => void;
  /** What adds another one. `open` opens it once it is there. */
  children?: (open: () => void) => ReactNode;
}

/** What each row is known by as long as it is there, wherever it is by then: so what is open or typed in stays with its item. */
export function useKeys(items: readonly unknown[], { nameOf, isChanged }: Pick<Props, "nameOf" | "isChanged">) {
  const held = useRef<{ items: readonly unknown[]; keys: number[]; next: number }>({ items: [], keys: [], next: 0 });
  if (held.current.items !== items) {
    const { items: before, keys: had } = held.current;
    let { next } = held.current;
    const keys = follow(before, items, isChanged).map((was) => (was === undefined ? next++ : had[was]));
    held.current = { items, keys, next };
  }
  return { keys: nameOf ? items.map(nameOf) : held.current.keys, held };
}

/** Things under each other. Each can be opened to change it, and when the order is the user's, moved and taken away. */
export function Ordered(props: Props) {
  const {
    label,
    items,
    say,
    least = 0,
    inside,
    onOpen,
    opens,
    under,
    more,
    areKept,
    away = "Remove",
    onChange,
    children,
    ...known
  } = props;
  const { keys, held } = useKeys(items, known);
  const [open, setOpen] = useState<number | string>();
  const list = useRef<HTMLUListElement>(null);
  /** What has the focus after the next drawing: the keys go along with what they move. */
  const next = useRef<{ at: number; by: number }>(undefined);
  useLayoutEffect(() => {
    const { at, by } = next.current ?? {};
    next.current = undefined;
    if (at === undefined) return;
    const row = list.current?.children[Math.min(at, items.length - 1)];
    // At an end, the way it came from is the one that is left.
    const buttons = [by, -(by ?? 0)].map((way) =>
      row?.querySelector<HTMLButtonElement>(`:scope > div:first-child > [data-by="${way}"]:enabled`),
    );
    const rest = list.current?.parentElement?.querySelector<HTMLElement>("button");
    (buttons.find(Boolean) ?? rest)?.focus();
  });
  const move = (item: unknown, at: number, by: 1 | -1) => {
    onChange?.(moveItem(item, at, by));
    next.current = { at: at + by, by };
  };
  const remove = (item: unknown, at: number) => {
    onChange?.(removeItem(item, at));
    next.current = { at, by: 0 };
    if (open === keys[at]) setOpen(undefined);
  };
  return (
    <div className={styles.ordered}>
      <ul ref={list} aria-label={label} hidden={items.length === 0}>
        {items.map((item, at) => {
          const { title, about, sign, id } = say(item, at);
          const key = keys[at];
          const isOpen = open === key;
          const words = (
            <span className={styles.words}>
              <span>{title}</span>
              {about && <small>{about}</small>}
            </span>
          );
          const button = (by: 1 | -1 | 0, name: string, tip: string, isOff: boolean, press: () => void) => (
            <Button
              kind="bare"
              icon={by === 0 ? "close" : by < 0 ? "up" : "down"}
              tip={tip}
              aria-label={name}
              data-by={by}
              disabled={isOff}
              onClick={press}
            />
          );
          return (
            <li key={key}>
              <div>
                {inside ? (
                  <button
                    type="button"
                    className={styles.open}
                    aria-expanded={isOpen}
                    onClick={() => setOpen(isOpen ? undefined : key)}
                  >
                    <Icon name={isOpen ? "down" : "right"} />
                    {words}
                  </button>
                ) : onOpen && opens?.(item) !== false ? (
                  <button
                    type="button"
                    className={`${styles.open} ${styles.leads}`}
                    data-leads={id}
                    onClick={() => onOpen(item)}
                  >
                    {sign}
                    {words}
                  </button>
                ) : (
                  <>
                    {sign}
                    {words}
                  </>
                )}
                {more?.(item)}
                {onChange && (
                  <>
                    {button(-1, `Move ${title} up`, "Up", at === 0, () => move(item, at, -1))}
                    {button(1, `Move ${title} down`, "Down", at === items.length - 1, () => move(item, at, 1))}
                    {!areKept && button(0, `${away} ${title}`, away, items.length <= least, () => remove(item, at))}
                  </>
                )}
              </div>
              {under?.(item)}
              {inside && isOpen && <div className={styles.inside}>{inside(item, at)}</div>}
            </li>
          );
        })}
      </ul>
      {children?.(() => setOpen(held.current.next))}
    </div>
  );
}

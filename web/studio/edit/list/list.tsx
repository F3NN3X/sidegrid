import { type KeyboardEvent, type MouseEvent, useRef, useState } from "react";
import type { Card, Pinned } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { Icon } from "../../../ui/icon.tsx";
import { Edge, type Side } from "../../frame/edge.tsx";
import { isCtrl, type isMore, isPlain } from "../../frame/keys/list.ts";
import { type Editing, titleOf } from "../editing.ts";
import { edgeOf, isCardOn, isRail, railTitle } from "../pinned/items.ts";
import { hide, lock } from "../several/commands.ts";
import { packageOf } from "../several/gone.tsx";
import { placeOf, useCardMenu } from "../several/menu.tsx";
import styles from "./list.module.css";

/** As people read a page: from the top, and in a row from the left. */
const inOrder = (cards: readonly Card[]) => cards.toSorted((a, b) => a.at[1] - b.at[1] || a.at[0] - b.at[0]);

/** What kind of widget it is, or what it needs to be one. */
function kindOf(card: Card, edit: Editing): string {
  const kind = isRail(card) ? railTitle(card as unknown as Pinned, edit.screen) : widgetOf(card, edit);
  if (!edit.isLayer) return kind;
  const { pages, drawer } = edit.screen.pinned?.find(({ id }) => id === card.id) ?? {};
  const on = pages?.map((id) => edit.screen.pages.find((page) => page.id === id)?.title ?? id).join(", ");
  const edge = edgeOf(card) ?? "in place";
  const words = [edge, kind !== titleOf(card, edit) && kind, drawer && "swiped in", on && `only on ${on}`]
    .filter(Boolean)
    .join(", ");
  return `${words.charAt(0).toUpperCase()}${words.slice(1)}`;
}

function widgetOf(card: Card, edit: Editing): string {
  if (packageOf(edit, card.widget)?.isMissing) return "Not installed";
  const title = edit.around.widgets.get(card.widget)?.doc?.title;
  return title ?? "Unavailable";
}

/**
 * Every card of the page, the hidden ones too. One can be chosen, several too, locked and hidden. `top`: where it begins when it has no
 * room beside the screen, under the pages.
 */
export function CardList(props: { edit: Editing; side: Side; top?: number; onClose: () => void }) {
  const { edit, side, top, onClose } = props;
  const { isLayer, page, picked, pick, choose, show } = edit;
  const { open, menu } = useCardMenu(edit);
  const list = useRef<HTMLUListElement>(null);
  /** The one that Tab leads to, and from where Shift chooses on. */
  const [at, setAt] = useState<string>();
  const cards = isLayer ? edit.cards : inOrder(page.cards);
  const first = cards.find(({ id }) => id === at) ?? cards.find((card) => picked.includes(card)) ?? cards[0];

  const press = (card: Card, event: Parameters<typeof isMore>[0]) => {
    const ids = picked.map(({ id }) => id);
    if (event.shiftKey && first) {
      const [from, to] = [cards.indexOf(first), cards.indexOf(card)].sort((a, b) => a - b);
      return pick(cards.slice(from, (to ?? 0) + 1).map(({ id }) => id));
    }
    setAt(card.id);
    // One that is pinned to other pages only is seen on the first of those.
    const isAway = isLayer && !card.off && !isCardOn(card, page.id);
    const on = isAway ? edit.screen.pinned?.find(({ id }) => id === card.id) : undefined;
    if (on?.pages) show(on.pages[0]);
    if (!isCtrl(event)) return choose(card.id);
    pick(ids.includes(card.id) ? ids.filter((id) => id !== card.id) : [...ids, card.id]);
  };
  const onKeyDown = (event: KeyboardEvent) => {
    const now = cards.findIndex(({ id }) => id === first?.id);
    const to = { ArrowDown: now + 1, ArrowUp: now - 1, Home: 0, End: cards.length - 1 }[event.key];
    const next = to === undefined || !isPlain(event) ? undefined : cards[to];
    if (!next) return;
    event.preventDefault();
    setAt(next.id);
    list.current?.querySelector<HTMLElement>(`[data-line="${CSS.escape(next.id)}"]`)?.focus();
  };
  const asked = (card: Card) => (event: MouseEvent) => {
    event.preventDefault();
    if (!picked.includes(card)) choose(card.id);
    open(placeOf(event));
  };
  return (
    <section
      data-side
      data-part-of-window
      aria-label={isLayer ? "Pinned" : "On the page"}
      className={styles.panel}
      style={{ width: side.width, top }}
    >
      <div className={styles.box}>
        <header>
          <h2>{isLayer ? "Pinned" : "On page"}</h2>
          <Button kind="bare" icon="close" tip="Close" onClick={onClose} />
        </header>
        {cards.length === 0 && (
          <p className={styles.none}>{isLayer ? "No pinned items yet." : "This page is empty."}</p>
        )}
        <ul ref={list} onKeyDown={onKeyDown}>
          {cards.map((card) => {
            const { id, off, locked } = card;
            const title = titleOf(card, edit);
            const kind = kindOf(card, edit);
            const tab = card === first ? 0 : -1;
            const toggle = (
              icon: "lock" | "unlock" | "eye" | "eye-off",
              word: string,
              isOn: boolean,
              does: () => void,
            ) => (
              <button
                type="button"
                className={isOn ? `${styles.does} ${styles.is}` : styles.does}
                tabIndex={tab}
                aria-label={`${word} ${title}`}
                data-tip={word}
                onClick={does}
              >
                <Icon name={icon} />
              </button>
            );
            return (
              <li key={id} data-listed={id} data-hidden={off || undefined} data-on={picked.includes(card) || undefined}>
                <button
                  type="button"
                  data-line={id}
                  className={styles.line}
                  tabIndex={tab}
                  aria-pressed={picked.includes(card)}
                  aria-label={[title, kind !== title && kind, locked && "locked", off && "hidden"]
                    .filter(Boolean)
                    .join(", ")}
                  onClick={(event) => press(card, event)}
                  onContextMenu={asked(card)}
                >
                  <span>{title}</span>
                  {kind !== title && <small>{kind}</small>}
                </button>
                {toggle(locked ? "lock" : "unlock", locked ? "Unlock" : "Lock", locked === true, () =>
                  lock(edit, [card]),
                )}
                {toggle(off ? "eye-off" : "eye", off ? "Show" : "Hide", off === true, () => hide(edit, [card]))}
              </li>
            );
          })}
        </ul>
      </div>
      <Edge
        side={{ ...side, open: true, setOpen: (isOpen) => !isOpen && onClose() }}
        at="left"
        label="Width of the list"
        hasClose
      />
      {menu}
    </section>
  );
}

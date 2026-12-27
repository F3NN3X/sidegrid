import { type CSSProperties, type KeyboardEvent, type ReactNode, useEffect, useLayoutEffect, useRef } from "react";
import { pageOver, pagesUnder } from "../../../engine/grid/together.ts";
import type { Page } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { useRested } from "../../draw/rested.ts";
import { Small } from "../../draw/small.tsx";
import { isKey, keysOf } from "../../frame/keys/list.ts";
import { isTaken } from "../../frame/keys.ts";
import { Tip } from "../../frame/tip.tsx";
import type { Editing } from "../editing.ts";
import styles from "./all.module.css";
import { inGroups } from "./changes.ts";
import { firstOf } from "./groups.ts";
import { usePull } from "./pull.tsx";

interface Props {
  edit: Editing;
  onClose: () => void;
  /** Asks what can be done with one, beside this or at the pointer. */
  onMore: (page: Page, event: React.MouseEvent) => void;
  onKeyDown: (page: Page, event: KeyboardEvent) => void;
  /** Its name, or the field for it while it gets another one. */
  nameOf: (page: Page) => ReactNode;
}

/** Every page as a picture, over the canvas. A press opens one. They can be pulled into another order. */
export function AllPages({ edit, onClose, onMore, onKeyDown, nameOf }: Props) {
  const { id, screen, page: open, show } = edit;
  const { pages, size } = screen;
  // What is typed or pulled elsewhere isn't drawn on every one of them each time.
  const drawn = useRested(screen);
  const own = useRef<HTMLElement>(null);
  const list = useRef<HTMLUListElement>(null);
  const pull = usePull(edit, list);
  /** Escape is about that then. */
  const { isPulled } = pull;

  useLayoutEffect(() => {
    // What they lie over can't be seen, so nothing leads there either.
    const nav = own.current?.parentElement;
    const under = [...(nav?.children ?? []), ...(nav?.parentElement?.children ?? [])].filter(
      (one) => one !== nav && one !== own.current && !one.matches("[inert], [data-keys-note]"),
    );
    for (const one of under) one.setAttribute("inert", "");
    return () => {
      for (const one of under) one.removeAttribute("inert");
    };
  }, []);
  useEffect(() => {
    list.current?.querySelector<HTMLElement>('[aria-current="page"]')?.focus();
  }, []);
  useEffect(() => {
    // Before the canvas hears of it: Escape closes the top thing only.
    const typed = (event: globalThis.KeyboardEvent) => {
      if (!isKey(event, "close") || isTaken(event) || isPulled.current) return;
      event.preventDefault();
      event.stopPropagation();
      onClose();
    };
    window.addEventListener("keydown", typed, true);
    return () => window.removeEventListener("keydown", typed, true);
  }, [onClose, isPulled]);

  const goTo = (page: Page) => {
    show(page.id);
    onClose();
  };
  return (
    <section ref={own} data-all-pages aria-label="All pages" className={styles.all}>
      <header>
        <h2>All pages</h2>
        <small>{pages.length === 1 ? "1 page" : `${pages.length} pages`}</small>
        <Button kind="bare" icon="close" tip={`Close (${keysOf("close")})`} onClick={onClose} />
      </header>
      {pages.length > 1 && (
        <Tip name="pages" className={styles.learn}>
          Pull a page to where it should be, or onto another one: then the two are a group.
        </Tip>
      )}
      <ul ref={list} style={{ "--shape": size.width / size.height } as CSSProperties}>
        {inGroups(pages).map((page, at, pages) => {
          const shown = page.cards.filter(({ off }) => !off).length;
          const over = pageOver(page, pages);
          const count = pagesUnder(page, pages).length;
          const first = firstOf(page, pages).id;
          const next = pages[at + 1];
          const isEnd = !next || firstOf(next, pages).id !== first;
          const { line, side, into } = pull.marks;
          // Behind a whole group is behind its last page.
          const isLine = side === "after" && !into ? line === first && isEnd : line === page.id;
          return (
            <li
              key={page.id}
              data-page-tile={page.id}
              data-grouped={over || count > 0 ? (over ? (isEnd ? "last" : "in") : "first") : undefined}
              data-carried={(pull.id && (pull.id === page.id || pull.id === first)) || undefined}
              data-mark={isLine ? side : undefined}
              data-into={into === first || undefined}
            >
              <button
                type="button"
                data-page={page.id}
                className={styles.face}
                aria-current={page.id === open.id ? "page" : undefined}
                aria-label={page.title}
                onPointerDown={(event) => pull.begin(page, event)}
                onClick={() => goTo(page)}
                onKeyDown={(event) => onKeyDown(page, event)}
                onContextMenu={(event) => onMore(page, event)}
              >
                <Small name={`mine/${id}`} screen={drawn} page={page.id} />
              </button>
              <div className={styles.under}>
                {nameOf(page)}
                <small>
                  {over
                    ? `In ${over.title}`
                    : count > 0
                      ? `Group of ${count + 1} pages`
                      : shown === 1
                        ? "1 widget"
                        : `${shown} widgets`}
                </small>
                <Button
                  kind="bare"
                  icon="more"
                  tip={`More for ${page.title}`}
                  aria-haspopup="menu"
                  onClick={(event) => onMore(page, event)}
                />
              </div>
            </li>
          );
        })}
      </ul>
      {pull.hint}
    </section>
  );
}

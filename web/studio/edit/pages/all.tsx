import {
  type CSSProperties,
  type KeyboardEvent,
  type PointerEvent,
  type ReactNode,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { pageOver } from "../../../engine/grid/together.ts";
import type { Page } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { useRested } from "../../draw/rested.ts";
import { Small } from "../../draw/small.tsx";
import { follow } from "../../frame/follow.ts";
import { isKey, keysOf } from "../../frame/keys/list.ts";
import { isTaken } from "../../frame/keys.ts";
import { learned, Tip } from "../../frame/tip.tsx";
import type { Editing } from "../editing.ts";
import styles from "./all.module.css";
import { orderPage } from "./changes.ts";

/** So near an end of what is scrolled it goes on, by so many px each time it is drawn. */
const [NEAR, STEP] = [60, 12];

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
  const { id, file, screen, page: open, show } = edit;
  const { pages, size } = screen;
  // What is typed or pulled elsewhere isn't drawn on every one of them each time.
  const drawn = useRested(screen);
  const own = useRef<HTMLElement>(null);
  const list = useRef<HTMLUListElement>(null);
  /** Escape is about that then. */
  const isDragged = useRef(false);
  const [carried, setCarried] = useState<{ id: string; before: string | undefined }>();

  useLayoutEffect(() => {
    // What they lie over can't be seen, so nothing leads there either.
    const nav = own.current?.parentElement;
    const under = [...(nav?.children ?? []), ...(nav?.parentElement?.children ?? [])].filter(
      (one) => one !== nav && one !== own.current && !one.hasAttribute("inert"),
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
      if (!isKey(event, "close") || isTaken(event) || isDragged.current) return;
      event.preventDefault();
      event.stopPropagation();
      onClose();
    };
    window.addEventListener("keydown", typed, true);
    return () => window.removeEventListener("keydown", typed, true);
  }, [onClose]);

  const drag = (own: Page, event: PointerEvent) => {
    if (event.button !== 0) return;
    let at = { x: event.clientX, y: event.clientY };
    let before: string | undefined;
    let frame = 0;
    /** Before the first one that comes after the pointer, row by row. */
    const look = () => {
      const tiles = [...(list.current?.querySelectorAll<HTMLElement>("[data-page-tile]") ?? [])];
      const next = tiles.find((tile) => {
        const { left, width, top, bottom } = tile.getBoundingClientRect();
        return at.y < top || (at.y < bottom && at.x < left + width / 2);
      });
      before = next?.dataset.pageTile;
      setCarried((now) => (now?.before === before && now ? now : { id: own.id, before }));
    };
    const scroll = () => {
      frame = requestAnimationFrame(scroll);
      const box = list.current?.getBoundingClientRect();
      const by = !box ? 0 : at.y < box.top + NEAR ? -STEP : at.y > box.bottom - NEAR ? STEP : 0;
      if (by === 0) return;
      list.current?.scrollBy(0, by);
      look();
    };
    follow(event.nativeEvent, {
      cursor: "grabbing",
      onBegin() {
        isDragged.current = true;
        scroll();
      },
      onMove(event) {
        at = { x: event.clientX, y: event.clientY };
        look();
      },
      onEnd(isDone) {
        cancelAnimationFrame(frame);
        isDragged.current = false;
        setCarried(undefined);
        if (isDone) {
          file.change(orderPage(own.id, before));
          learned("pages");
        }
      },
    });
  };
  const goTo = (page: Page) => {
    show(page.id);
    onClose();
  };
  const last = pages.at(-1)?.id;
  return (
    <section ref={own} data-all-pages aria-label="All pages" className={styles.all}>
      <header>
        <h2>All pages</h2>
        <small>{pages.length === 1 ? "1 page" : `${pages.length} pages`}</small>
        <Button kind="bare" icon="close" tip={`Close (${keysOf("close")})`} onClick={onClose} />
      </header>
      {pages.length > 1 && (
        <Tip name="pages" className={styles.learn}>
          Pull a page to where it should be, or press Ctrl with an arrow key.
        </Tip>
      )}
      <ul ref={list} style={{ "--shape": size.width / size.height } as CSSProperties}>
        {pages.map((page) => {
          const shown = page.cards.filter(({ off }) => !off).length;
          const over = pageOver(page, pages);
          const mark = !carried ? undefined : carried.before === page.id ? "before" : undefined;
          return (
            <li
              key={page.id}
              data-page-tile={page.id}
              data-under={over && ""}
              data-carried={carried?.id === page.id || undefined}
              data-mark={mark ?? (carried && !carried.before && page.id === last ? "after" : undefined)}
            >
              <button
                type="button"
                data-page={page.id}
                className={styles.face}
                aria-current={page.id === open.id ? "page" : undefined}
                aria-label={page.title}
                onPointerDown={(event) => drag(page, event)}
                onClick={() => goTo(page)}
                onKeyDown={(event) => onKeyDown(page, event)}
                onContextMenu={(event) => onMore(page, event)}
              >
                <Small name={`mine/${id}`} screen={drawn} page={page.id} />
              </button>
              <div className={styles.under}>
                {nameOf(page)}
                <small>{over ? `Under ${over.title}` : shown === 1 ? "1 widget" : `${shown} widgets`}</small>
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
    </section>
  );
}

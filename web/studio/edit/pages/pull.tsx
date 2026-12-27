// Pulling a page with a pointer: between others, onto one of them, or out of its group. The same over the canvas and in all pages.
import { type PointerEvent, type ReactNode, type RefObject, useLayoutEffect, useRef, useState } from "react";
import { pageOver } from "../../../engine/grid/together.ts";
import type { Page } from "../../../formats/types.ts";
import { follow } from "../../frame/follow.ts";
import { learned } from "../../frame/tip.tsx";
import type { Editing } from "../editing.ts";
import { drop, withOwn } from "./grouping.ts";
import styles from "./groups.module.css";
import { dropPage, isFirst, marksOf, type Spot, seenIn, spotAt } from "./groups.ts";

/** So near an end of what is scrolled it goes on, by so many px each time it is drawn. */
const [NEAR, STEP] = [60, 12];
/** The row is short, and what is aimed at shouldn't run away. */
const [NEAR_ROW, STEP_ROW] = [28, 5];
/** So far from a row it isn't meant any more. */
const FAR = 90;
/** From the pointer to what is said of it, and the least to the edge of the window. */
const [BESIDE, RIM] = [16, 8];

interface Pulled {
  id: string;
  /** Undefined: it stays where it was. */
  spot: Spot | undefined;
}

/** What would come of it, in words. */
function wordsOf({ screen: { pages } }: Editing, page: Page, spot: Spot | undefined): string {
  if (!spot) return "It stays here";
  const over = pageOver(page, pages);
  if (spot.into === undefined) return over ? `Out of the group ${over.title}` : "Move it here";
  if (spot.into === over?.id) return "Move it here";
  const to = pages.find(({ id }) => id === spot.into);
  return to ? (isFirst(to, pages) ? `Into the group ${to.title}` : `Make a group with ${to.title}`) : "";
}

/** `list` holds the pages, each with `data-page-tile`. `isRow`: they are beside each other in one row, and only have `data-page`. */
export function usePull(edit: Editing, list: RefObject<HTMLElement | null>, { isRow = false } = {}) {
  /** Somebody else can change the screen while a page is pulled. */
  const now = useRef(edit);
  now.current = edit;
  const isPulled = useRef(false);
  const at = useRef({ x: 0, y: 0 });
  const said = useRef<HTMLParagraphElement>(null);
  const [pulled, setPulled] = useState<Pulled>();
  const carry = () => {
    const { current: node } = said;
    if (!node) return;
    const x = Math.max(RIM, Math.min(at.current.x + BESIDE, window.innerWidth - node.offsetWidth - RIM));
    const y = Math.min(at.current.y + BESIDE, window.innerHeight - node.offsetHeight - RIM);
    node.style.translate = `${x}px ${y}px`;
  };
  useLayoutEffect(carry);

  /** `onDone`: it was let go, and that did something. */
  const begin = ({ id }: Page, event: PointerEvent, onDone?: () => void) => {
    // In the row a finger goes through the pages.
    if (event.button !== 0 || (isRow && event.pointerType === "touch")) return;
    at.current = { x: event.clientX, y: event.clientY };
    let spot: Spot | undefined;
    let frame = 0;
    const look = () => {
      const { pages } = now.current.screen;
      const box = list.current?.getBoundingClientRect();
      if (!box) return;
      const all = [
        ...(list.current?.querySelectorAll<HTMLElement>(isRow ? "[data-page]" : "[data-page-tile]") ?? []),
      ].map((node) => {
        const { left, right, top, bottom } = node.getBoundingClientRect();
        return { id: node.dataset.pageTile ?? node.dataset.page ?? "", left, right, top, bottom };
      });
      const isFar = isRow && (at.current.y < box.top - FAR || at.current.y > box.bottom + FAR);
      const { tiles, x, y } = seenIn(all, box, at.current.x, isRow ? (box.top + box.bottom) / 2 : at.current.y);
      const next = isFar ? undefined : spotAt(pages, id, tiles, x, y);
      const after = next && dropPage(id, next)(now.current.screen);
      spot = after && after !== now.current.screen ? next : undefined;
      setPulled((was) =>
        was?.id === id && was.spot?.into === spot?.into && was.spot?.before === spot?.before && !was.spot === !spot
          ? was
          : { id, spot },
      );
      carry();
    };
    const scroll = () => {
      frame = requestAnimationFrame(scroll);
      const box = list.current?.getBoundingClientRect();
      if (!box) return;
      const [to, from, end] = isRow ? [at.current.x, box.left, box.right] : [at.current.y, box.top, box.bottom];
      const [near, step] = isRow ? [NEAR_ROW, STEP_ROW] : [NEAR, STEP];
      const by = to < from + near ? -step : to > end - near ? step : 0;
      if (by === 0) return;
      list.current?.scrollBy(isRow ? by : 0, isRow ? 0 : by);
      look();
    };
    follow(event.nativeEvent, {
      cursor: "grabbing",
      onBegin() {
        isPulled.current = true;
        scroll();
      },
      onMove(event) {
        at.current = { x: event.clientX, y: event.clientY };
        look();
      },
      onEnd(isDone) {
        cancelAnimationFrame(frame);
        isPulled.current = false;
        setPulled(undefined);
        if (!isDone || !spot) return;
        learned("pages");
        if (drop(now.current, id, spot)) onDone?.();
      },
    });
  };

  const { pages } = edit.screen;
  const own = pages.find((one) => one.id === pulled?.id);
  const hint: ReactNode = pulled && own && (
    // What came of it is read out once it is let go.
    <p ref={said} aria-hidden="true" data-pull-hint className={styles.hint} data-into={pulled.spot?.into && ""}>
      <span>{`${own.title}${withOwn(own, pages)}`}</span>
      <b>{wordsOf(edit, own, pulled.spot)}</b>
    </p>
  );
  return { begin, isPulled, id: pulled?.id, marks: pulled?.spot ? marksOf(pages, pulled.spot) : {}, hint };
}

import { type RefObject, useEffect, useLayoutEffect } from "react";
import { stopsIn } from "./parts.ts";

/** One of several under each other, which can go while the others stay. */
const ROW = "li, tr, article";
/** What is over the rest and goes again. */
const OVER = "dialog, [popover]";

/** Where something is, for when it is gone. */
interface Seat {
  /** What it was in, from the inside out. */
  around: Element[];
  /** The rows it was in, from the inside out: in which list, which one of it, and which of the row's stops had the focus. */
  rows: { list: Element; row: Element; at: number; stop: number }[];
}

function seatOf(node: Element): Seat {
  const seat: Seat = { around: [], rows: [] };
  for (let at: Element | null = node; at; at = at.parentElement) {
    if (at !== node && at.matches("main, aside, [popover]")) seat.around.push(at);
    const list = at.parentElement;
    if (list && at.matches(ROW))
      seat.rows.push({
        list,
        row: at,
        at: [...list.children].indexOf(at),
        stop: stopsIn(at).indexOf(node as HTMLElement),
      });
  }
  return seat;
}

/** Where the keys go on when what was in a row is gone: in the same place of it, or of the next one when the whole row went. */
function inRow({ rows }: Seat): HTMLElement | undefined {
  for (const { list, row, at, stop } of rows) {
    if (!list.isConnected) continue;
    const left = [...list.children].filter((one) => one.matches(ROW));
    const its = row.isConnected ? row : left[Math.min(at, left.length - 1)];
    const stops = its ? stopsIn(its) : [];
    if (stops.length > 0) return stops[Math.min(Math.max(stop, 0), stops.length - 1)];
  }
  return undefined;
}

/** What had the focus last. */
let last: Element | undefined;

/**
 * For what comes among the rest and asks something: it has the focus when it comes, and what had it before has it again when it goes. That
 * can be off for a moment, and has it as soon as it isn't.
 */
export function useFocusTaken(box: RefObject<HTMLElement | null>) {
  useLayoutEffect(() => {
    const own = box.current;
    const now = document.activeElement;
    const from = now === document.body ? last : now;
    own?.focus();
    return () => {
      if (!(from instanceof HTMLElement) || !(own?.contains(document.activeElement) || own?.contains(last ?? null)))
        return;
      from.focus();
      last = from;
    };
  }, [box]);
}

/** The keys can lead to what lies under something that stays while the rest is scrolled: a head, notes at the end, or a card in the corner. Then it is
 * scrolled on. */
function uncover(node: Element) {
  const { left, top, bottom, width, height } = node.getBoundingClientRect();
  const inwards = Math.min(height / 2, 2);
  let over = [top + inwards, bottom - inwards]
    .map((y) => document.elementFromPoint(left + width / 2, y))
    .find((one) => one && !node.contains(one) && !one.contains(node));
  if (!over) return;
  while (over && !/sticky|fixed/.test(getComputedStyle(over).position)) over = over.parentElement ?? undefined;
  if (!over || over.contains(node)) return;
  const its = over.getBoundingClientRect();
  let box = node.parentElement;
  while (box && !(box.scrollHeight > box.clientHeight && /auto|scroll/.test(getComputedStyle(box).overflowY)))
    box = box.parentElement;
  if (!box) return;
  // Whether it stays at the top or at the end of what is scrolled. What lies wholly under it says nothing of that.
  const room = box.getBoundingClientRect();
  const isHead = its.top - room.top < room.bottom - its.bottom;
  // What is higher than there is room for is seen from its top.
  const most = Math.max(0, top - room.top - ROOM);
  box.scrollBy(0, isHead ? top - its.bottom - ROOM : Math.min(bottom - its.top + ROOM, most));
}
const ROOM = 8;

/**
 * Keeps the focus in the window. What has it can go away or be off for a moment, and the browser then gives it to nobody: the next Tab
 * would begin at the top. It comes back to what had it, or else goes to the next row when a row went, or to the card or the middle that it
 * was in.
 */
export function useFocusKept() {
  useEffect(() => {
    let seat: Seat = { around: [], rows: [] };
    /** Where the focus was before something opened over it. */
    let under: { over: Element; seat: Seat } | undefined;
    /** The row can't be used while it is being deleted: the focus is here so long, and goes on to the next one when that is there. */
    let waits: { seat: Seat; at: Element } | undefined;
    const isOff = () => !last?.isConnected || last.matches(":disabled");
    const got = (event: FocusEvent) => {
      const before = last;
      waits = undefined;
      last = event.target as Element;
      const over = last.closest(OVER);
      if (!over) under = undefined;
      else if (under?.over !== over && before && !over.contains(before)) under = { over, seat };
      seat = seatOf(last);
      const now = last;
      if (now.matches(":focus-visible")) requestAnimationFrame(() => now === last && uncover(now));
    };
    // Whoever presses beside everything wants it nowhere. What goes away says the same, so it is looked at when it is gone.
    const lost = () =>
      queueMicrotask(() => {
        if (document.activeElement === document.body && !isOff()) last = undefined;
      });
    const watcher = new MutationObserver(() => {
      if (waits && document.activeElement === waits.at) return inRow(waits.seat)?.focus();
      if (!last || document.activeElement !== document.body) return;
      if (last.isConnected) return last.matches(":disabled") ? undefined : (last as HTMLElement).focus();
      // The question about a row is gone, and the row with it.
      const from = under && !under.over.isConnected ? under.seat : seat;
      const row = inRow(from);
      if (row) return row.focus();
      const at = from.around.find((one) => one.isConnected) ?? document.querySelector("main");
      if (!(at instanceof HTMLElement)) return;
      at.focus();
      if (from.rows.length > 0) waits = { seat: from, at };
    });
    // What is given the focus so the keys go on from there only shows it to who goes through the window with them (ui/base.css).
    const root = document.documentElement;
    root.dataset.by = "pointer";
    const used = (event: Event) => {
      if (!(event instanceof KeyboardEvent)) root.dataset.by = "pointer";
      else if (/^(Tab|Arrow|F6)/.test(event.key)) delete root.dataset.by;
    };
    for (const one of ["pointerdown", "keydown"]) document.addEventListener(one, used, true);
    document.addEventListener("focusin", got);
    document.addEventListener("focusout", lost);
    // Values that change are text, and that isn't watched.
    watcher.observe(document.body, { childList: true, subtree: true, attributeFilter: ["disabled"] });
    return () => {
      for (const one of ["pointerdown", "keydown"]) document.removeEventListener(one, used, true);
      document.removeEventListener("focusin", got);
      document.removeEventListener("focusout", lost);
      watcher.disconnect();
    };
  }, []);
}

// Whether the picker is open, and where: over the canvas until that is pressed, or beside the screen until it is closed.
import { useCallback, useEffect, useRef, useState } from "react";
import type { Around } from "../../draw/around.ts";
import { type Side, useSide } from "../../frame/edge.tsx";
import { keep, kept } from "../../frame/kept.ts";
import { widgetsOf } from "../../pick/widget/kinds.ts";

const WIDTH = { name: "picker", usual: [340], least: 280, most: 620 } as const;
const KEPT = "picker";
/** It is pinned: and was open when Edit was left, or not. */
const [OPEN, SHUT] = ["open", "shut"];

export interface Picker {
  isOpen: boolean;
  isPinned: boolean;
  side: Side;
  open: () => void;
  /** The focus goes back to where it was before, when it is in the picker. */
  close: () => void;
  pin: (isPinned: boolean) => void;
}

/** What it lies over. */
export const CANVAS = "data-canvas-ground";
/** The part of the page that is the picker. */
export const thePicker = () => document.querySelector<HTMLElement>("[data-picker]");
export const focusSearch = () => thePicker()?.querySelector<HTMLInputElement>("input[type=search]")?.focus();

export function usePicker(around: Around): Picker {
  useEffect(() => {
    // Every widget's file is looked through for that, so it is done before somebody asks for them.
    const soon = requestIdleCallback(() => widgetsOf(around));
    return () => cancelIdleCallback(soon);
  }, [around]);
  const [before] = useState(() => kept(KEPT));
  const [isOpen, setOpen] = useState(before === OPEN);
  const [isPinned, setPinned] = useState(before === OPEN || before === SHUT);
  const from = useRef<Element | null>(null);
  const side = useSide(WIDTH);
  const open = useCallback(() => {
    // Asked for again from inside, it still goes back to where it came from.
    if (!thePicker()?.contains(document.activeElement)) from.current = document.activeElement;
    setOpen(true);
    if (isPinned) keep(KEPT, OPEN);
  }, [isPinned]);
  const close = useCallback(() => {
    if (thePicker()?.contains(document.activeElement)) {
      const isThere = from.current?.isConnected && from.current !== document.body;
      const to = isThere ? from.current : document.querySelector("[data-adds]");
      (to as HTMLElement | null)?.focus({ preventScroll: true });
    }
    setOpen(false);
    if (isPinned) keep(KEPT, SHUT);
  }, [isPinned]);
  const pin = useCallback((next: boolean) => {
    setPinned(next);
    keep(KEPT, next ? OPEN : "");
  }, []);
  return { isOpen, isPinned, side, open, close, pin };
}

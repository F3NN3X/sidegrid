// The keys and widgets on a rail, as the canvas knows them: each is pressed on its own, though the rail is one thing that is moved.
import { type PointerEvent, useLayoutEffect, useRef, useState } from "react";
import type { Box } from "../../../engine/grid/place.ts";
import { styleOf } from "../place/ghost.tsx";
import type { DeskApi } from "./api.ts";
import styles from "./over.module.css";

interface Seen {
  id: string;
  box: Box;
}

/** Where they are seen, in px of the display. Those that are scrolled out of a full rail aren't. */
function seenOn(desk: DeskApi, rail: string): Seen[] {
  const { scrollTop = 0, scrollLeft = 0 } = desk.node(rail)?.querySelector(".scrolled") ?? {};
  return (desk.spots.get(rail) ?? []).flatMap(({ id, box, within }) => {
    if (!within) return [{ id, box }];
    const left = Math.max(box.left - scrollLeft, within.left);
    const top = Math.max(box.top - scrollTop, within.top);
    const width = Math.min(box.left - scrollLeft + box.width, within.left + within.width) - left;
    const height = Math.min(box.top - scrollTop + box.height, within.top + within.height) - top;
    return width > 0 && height > 0 ? [{ id, box: { left, top, width, height } }] : [];
  });
}

/** The one under the pointer. Undefined: it is on the rail itself. */
export function spotAt(desk: DeskApi, rail: string, event: { clientX: number; clientY: number }): string | undefined {
  const { x, y } = desk.at(event);
  const isIn = ({ box }: Seen) => x >= box.left && x < box.left + box.width && y >= box.top && y < box.top + box.height;
  return seenOn(desk, rail).find(isIn)?.id;
}

/** Brings one that is scrolled out of a full rail into sight. */
function bring(desk: DeskApi, rail: string, id: string) {
  const window = desk.node(rail)?.querySelector(".scrolled");
  const spot = desk.spots.get(rail)?.find((one) => one.id === id);
  if (!window || !spot?.within) return;
  const { box, within } = spot;
  window.scrollTo({
    left: box.left - within.left - (within.width - box.width) / 2,
    top: box.top - within.top - (within.height - box.height) / 2,
  });
}

/** Which one the pointer is on, for the frame of a rail. */
export function usePointed(desk: DeskApi) {
  const [pointed, setPointed] = useState<{ rail: string; id: string }>();
  const over = (rail: string) => ({
    onPointerMove: (event: PointerEvent) => {
      const id = event.buttons === 0 ? spotAt(desk, rail, event) : undefined;
      setPointed((now) => (now?.id === id && now?.rail === rail ? now : id ? { rail, id } : undefined));
    },
    onPointerLeave: () => setPointed(undefined),
  });
  return { pointed, over };
}

/** A line round one of them: it is chosen, or a press would choose it. */
export function SpotRing({ desk, rail, id, isChosen }: { desk: DeskApi; rail: string; id: string; isChosen: boolean }) {
  const [box, setBox] = useState<Box>();
  const latest = useRef(desk);
  latest.current = desk;
  useLayoutEffect(() => {
    if (isChosen) bring(latest.current, rail, id);
  }, [rail, id, isChosen]);
  useLayoutEffect(() => {
    const look = () => setBox(seenOn(desk, rail).find((one) => one.id === id)?.box);
    look();
    const node = desk.node(rail);
    // It scrolls to the key of the page that is shown.
    node?.addEventListener("scroll", look, true);
    return () => node?.removeEventListener("scroll", look, true);
  }, [desk, rail, id]);
  return box && <i className={styles.spot} data-chosen={isChosen ? "" : undefined} style={styleOf(box)} />;
}

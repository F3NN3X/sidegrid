import { type PointerEvent, useState } from "react";
import type { Box } from "../../../engine/grid/place.ts";
import { follow } from "../../frame/follow.ts";
import type { DeskApi } from "../desk/api.ts";
import styles from "../desk/over.module.css";
import type { Editing } from "../editing.ts";
import { styleOf } from "../place/ghost.tsx";

const touches = (a: Box, b: Box) =>
  a.left < b.left + b.width && b.left < a.left + a.width && a.top < b.top + b.height && b.top < a.top + a.height;

const NONE: readonly string[] = [];

/** A frame that is pulled over free ground: it chooses every card it touches but the locked ones. A press there chooses none. */
export function useMarquee({ page, picked, pick }: Editing, desk: DeskApi) {
  const [now, setNow] = useState<{ box: Box; ids: readonly string[] }>();
  const begin = (event: PointerEvent, isMore: boolean) => {
    const from = desk.at(event);
    /** Those that were chosen before stay so with it. */
    const before = isMore ? picked.map(({ id }) => id) : NONE;
    const free = page.cards.filter(({ locked }) => !locked);
    let ids = before;
    follow(event.nativeEvent, {
      cursor: "crosshair",
      onBegin: () => {},
      onMove(event) {
        const to = desk.at(event);
        const box = {
          left: Math.min(from.x, to.x),
          top: Math.min(from.y, to.y),
          width: Math.abs(to.x - from.x),
          height: Math.abs(to.y - from.y),
        };
        const over = free.filter(({ id }) => {
          const own = desk.boxes.get(id);
          return own !== undefined && touches(own, box);
        });
        ids = [...new Set([...before, ...over.map(({ id }) => id)])];
        setNow({ box, ids });
      },
      onEnd(isDone) {
        setNow(undefined);
        if (isDone) pick(ids);
      },
      onStill: () => !isMore && pick(NONE),
    });
  };
  return {
    begin,
    framed: now?.ids ?? NONE,
    frame: now && <div data-marquee className={styles.marquee} style={styleOf(now.box)} />,
  };
}

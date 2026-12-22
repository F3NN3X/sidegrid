// How large a picture has to be: made for every screen of the user's, so one does for all of them.
import { useMemo } from "react";
import type { Around } from "../draw/around.ts";
import type { Size } from "./adding.ts";

/** The usual monitor, as long as there is no screen. */
const USUAL: Size = { width: 1920, height: 1080 };
/** A background that drifts or zooms is drawn up to so much larger (engine.css). */
const MOVES = 1.1;
/** No picture is larger on a side: the server's LARGEST_SIDE. */
const LARGEST = 8192;

const side = (px: number) => Math.min(Math.ceil(px * MOVES), LARGEST);

/** The largest screen, and what a picture has to fill for it. */
export function useFills(around: Around | undefined): { screen: Size; fills: Size } {
  return useMemo(() => {
    const sizes = [...(around?.screens.values() ?? [])].flatMap(({ name, doc }) =>
      doc && name.startsWith("mine/") ? doc.size : [],
    );
    const screen = sizes.length
      ? { width: Math.max(...sizes.map((s) => s.width)), height: Math.max(...sizes.map((s) => s.height)) }
      : USUAL;
    return { screen, fills: { width: side(screen.width), height: side(screen.height) } };
  }, [around]);
}

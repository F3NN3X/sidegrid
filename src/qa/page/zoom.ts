import { useSyncExternalStore } from "react";
import type { Canvas } from "@/qa/engine";
import { moveOldKeys } from "@/lib/stored-names";

/**
 * The stage's zoom, one per canvas: Fit (the largest zoom at which everything drawn fits the stage) or a fixed one (1 is the frames' own px).
 * It is a view choice, kept in the browser for the next visit; a canvas with none chosen opens on its own default.
 */
export type ZoomMode = "fit" | number;

export const ZOOM_KEY = "sidegrid.qa.zoom.v1";

moveOldKeys(); // what an older version stored under its old name
/** The zooms − and + step through. */
export const ZOOM_STEPS: readonly number[] = [0.1, 0.15, 0.2, 0.25, 0.33, 0.5, 0.67, 0.75, 1, 1.25, 1.5, 2, 3, 4];
/** Where a canvas opens: a Screen's page is wider than the stage and the Surfaces' page rail 1500 px tall, so they open fitted; Sizes and Free at their own px. */
export const DEFAULT_ZOOM: Readonly<Record<Canvas, ZoomMode>> = { sizes: 1, screen: "fit", free: 1, surfaces: "fit" };

/** Space between a canvas's frames (`gap-7`), and what a frame's caption adds under it, in px. */
const GAP = 28;
const CAPTION = 24;
/** Sizes' Fit never draws a frame smaller than half or larger than four times its px; the other canvases fit down to a tenth, never up. */
export const SIZES_FIT = [0.5, 4] as const;
export const OTHER_FIT = [0.1, 1] as const;

/** The height `frames` take wrapped into rows of `width` px, a frame with its caption, in px. */
export function rowsHeight(frames: readonly { px: { w: number; h: number } }[], width: number): number {
  let x = 0;
  let row = 0;
  let total = 0;
  for (const f of frames) {
    if (x > 0 && x + f.px.w > width) {
      total += row + GAP;
      x = 0;
      row = 0;
    }
    x += f.px.w + GAP;
    row = Math.max(row, f.px.h + CAPTION);
  }
  return total + row;
}

/** How a canvas lays its content out: the narrowest it can be, and its height in a given width (px, before any zoom). */
export interface Layout {
  minWidth: number;
  height: (width: number) => number;
}

/** Frames wrapped into rows, as a flex-wrap lays them. */
export const rowsLayout = (frames: readonly { px: { w: number; h: number } }[]): Layout => ({ minWidth: Math.max(0, ...frames.map((f) => f.px.w)), height: (width) => rowsHeight(frames, width) });

/** The largest zoom (in steps of 5 %, within `range`) at which `layout` fits `avail`'s width and height. */
export function fitLayout(layout: Layout, avail: { w: number; h: number }, range: readonly [number, number] = SIZES_FIT): number {
  if (layout.minWidth <= 0 || avail.w <= 0 || avail.h <= 0) return 1;
  for (let k = range[1]; k > range[0]; k = Math.round((k - 0.05) * 100) / 100) {
    const width = avail.w / k;
    if (layout.minWidth <= width && layout.height(width) * k <= avail.h) return k;
  }
  return range[0];
}

/** The largest zoom (in steps of 5 %, within `range`) at which `frames` wrapped into rows fit `avail`'s width and height. */
export const fitScale = (frames: readonly { px: { w: number; h: number } }[], avail: { w: number; h: number }, range: readonly [number, number] = SIZES_FIT): number => (frames.length ? fitLayout(rowsLayout(frames), avail, range) : 1);

/** Space between a canvas's frames, for layouts that place them themselves. */
export const FRAME_GAP = GAP;

/** The zoom a step from `zoom` lands on: the next of `ZOOM_STEPS` up or down, the ends holding. */
export function stepZoom(zoom: number, by: 1 | -1): number {
  const at = by > 0 ? ZOOM_STEPS.find((s) => s > zoom + 0.005) : [...ZOOM_STEPS].reverse().find((s) => s < zoom - 0.005);
  return at ?? (by > 0 ? ZOOM_STEPS[ZOOM_STEPS.length - 1] : ZOOM_STEPS[0]);
}

const isMode = (v: unknown): v is ZoomMode => v === "fit" || (typeof v === "number" && Number.isFinite(v) && v >= 0.1 && v <= 4);

/** The zooms a stored text holds, per canvas; what it cannot read is none. */
export function parseZooms(raw: string | null): Partial<Record<Canvas, ZoomMode>> {
  try {
    const v: unknown = JSON.parse(raw ?? "{}");
    if (!v || typeof v !== "object") return {};
    return Object.fromEntries(Object.entries(v).filter(([, m]) => isMode(m)));
  } catch {
    return {};
  }
}

const storage = (): Storage | undefined => {
  try {
    return window.localStorage;
  } catch {
    return undefined;
  }
};

let chosen: Partial<Record<Canvas, ZoomMode>> = parseZooms(storage()?.getItem(ZOOM_KEY) ?? null);
const listeners = new Set<() => void>();

/** The zoom the owner chose for a canvas (and the design scenes' own start), kept in the browser. */
export const zoomStore = {
  get: () => chosen,
  subscribe: (fn: () => void) => (listeners.add(fn), () => void listeners.delete(fn)),
  set(canvas: Canvas, mode: ZoomMode) {
    chosen = { ...chosen, [canvas]: mode };
    try {
      storage()?.setItem(ZOOM_KEY, JSON.stringify(chosen));
    } catch {
      // a full or refused storage keeps the zoom for this visit
    }
    for (const fn of listeners) fn();
  },
  /** For tests: forget every choice. */
  reset() {
    chosen = {};
    for (const fn of listeners) fn();
  },
};

/** A canvas's zoom mode and how to change it; `start` is where it opens when none was chosen (default: the canvas's own). */
export function useZoomMode(canvas: Canvas, start: ZoomMode = DEFAULT_ZOOM[canvas]): [ZoomMode, (mode: ZoomMode) => void] {
  const all = useSyncExternalStore(zoomStore.subscribe, zoomStore.get);
  return [all[canvas] ?? start, (mode) => zoomStore.set(canvas, mode)];
}

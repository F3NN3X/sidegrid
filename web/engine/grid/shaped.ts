// How the card of a widget is shaped by the widget itself: a capsule, or flush with the edges of the screen. Pure.
import type { Card, Pinned, Widget } from "../../formats/types";
import { own } from "../own";
import type { Box } from "./place";

/** Its corners from the top left, clockwise: whether each is square. */
type Square = readonly [boolean, boolean, boolean, boolean];
export interface Shape {
  isCapsule?: boolean;
  square?: Square;
}

/** The word its widget says, or the setting that its widget names. */
export function shapeOf(card: Card | Pinned, widget: Widget | undefined): "capsule" | "flush" | undefined {
  const { shape, settings = [] } = widget ?? {};
  const id = shape?.startsWith("set.") ? shape.slice(4) : undefined;
  const setting = settings.find((one) => one.id === id);
  const usual = setting && "default" in setting ? setting.default : undefined;
  const word = id === undefined ? shape : (own(card.settings ?? {}, id) ?? usual);
  return word === "capsule" || word === "flush" ? word : undefined;
}

const known = new WeakMap<Widget, boolean>();

/** Whether it shows a cover that nothing may lie over. */
export function hasArtwork(widget: Widget | undefined): boolean {
  if (!widget) return false;
  const has = known.get(widget) ?? JSON.stringify(widget).includes('"artwork"');
  known.set(widget, has);
  return has;
}

const ends = ({ left, top, width, height }: Box) => ({ left, top, right: left + width, bottom: top + height });
/** Less than this apart two edges are one, in px. */
const SAME = 1;

/**
 * The same box as far as the edges of the screen, `all`, where nothing but `space` is between. `free` is what the pinned items leave: an edge
 * with one of them on it is none of the screen's. On the edge a bar lies along its corners are square, and the others stay as they are.
 */
export function flush(box: Box, free: Box, all: Box, space: number): { box: Box; square: Square } {
  const [own, room, screen] = [ends(box), ends(free), ends(all)];
  const isAt = (side: keyof typeof own) =>
    Math.abs(room[side] - screen[side]) < SAME && Math.abs(own[side] - screen[side]) < space + SAME;
  const at = { left: isAt("left"), top: isAt("top"), right: isAt("right"), bottom: isAt("bottom") };
  const [left, top] = [at.left ? screen.left : own.left, at.top ? screen.top : own.top];
  const [right, bottom] = [at.right ? screen.right : own.right, at.bottom ? screen.bottom : own.bottom];
  const isLying = box.width >= box.height;
  const isAlong = isLying ? at.top || at.bottom : at.left || at.right;
  const [across, down] = [isLying || !isAlong, !isLying || !isAlong];
  const [t, r, b, l] = [across && at.top, down && at.right, across && at.bottom, down && at.left];
  return {
    box: { left, top, width: right - left, height: bottom - top },
    square: [t || l, t || r, b || r, b || l],
  };
}

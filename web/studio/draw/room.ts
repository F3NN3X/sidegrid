// How large a widget is on a page, and where it has room there. The same for whoever puts one on a page.
import type { Box, Size } from "../../engine/grid/place.ts";
import type { Card, Page, Screen, Widget } from "../../formats/types.ts";
import type { Around } from "./around.ts";
import type { Boxes } from "./boxes.ts";
import { roomFor } from "./cards.ts";

type At = Card["at"];
type BoxOf = Pick<Boxes, "boxOf">;

/** Who asks: a widget as it is drawn wins over the one there is. */
export interface Asks {
  screen: Screen;
  around: Pick<Around, "widgets">;
  drawn?: { own: { widgets: Readonly<Record<string, unknown>> } };
}

/** What a widget is made for that doesn't say it. */
export const USUAL: Size = { width: 320, height: 200 };

/** So much of a cell less than usual changes nothing. */
const LITTLE = 0.25;

/** The least a widget can do with, in px. Undefined: it doesn't say. */
export const leastOf = ({ drawn, around }: Omit<Asks, "screen">, widget: string): Size | undefined =>
  ((drawn?.own.widgets[widget] as Widget | undefined) ?? around.widgets.get(widget)?.doc)?.size?.min;

/** Whether a widget can show something in these cells. */
export function hasLeast(asks: Omit<Asks, "screen">, { boxOf }: BoxOf, widget: string, at: At): boolean {
  const least = leastOf(asks, widget);
  if (!least) return true;
  const { width, height } = boxOf(at);
  return width >= least.width && height >= least.height;
}

/** Where the first cell begins, and how far it is from one to the next. */
export function cells({ screen }: Pick<Asks, "screen">, { boxOf }: BoxOf): Box {
  const { columns, rows } = screen.grid;
  const [first, last] = [boxOf([0, 0, 1, 1]), boxOf([columns - 1, rows - 1, 1, 1])];
  return {
    left: first.left,
    top: first.top,
    width: columns > 1 ? (last.left - first.left) / (columns - 1) : first.width,
    height: rows > 1 ? (last.top - first.top) / (rows - 1) : first.height,
  };
}

/** As large as a widget usually is, in the cells of this page, and never less than it can do with. */
export function usualSize(asks: Asks, { boxOf }: BoxOf, widget: string): [number, number] {
  const { columns, rows } = asks.screen.grid;
  const own = asks.around.widgets.get(widget)?.doc?.size;
  const { width, height } = own?.usual ?? own?.min ?? USUAL;
  const { width: across, height: down } = cells(asks, { boxOf });
  // Rather larger than smaller: a gauge in a flat card is a number again.
  let [w, h] = [width / across, height / down].map((count) => Math.max(1, Math.ceil(count - LITTLE))) as [
    number,
    number,
  ];
  const { min } = own ?? {};
  while (min && w < columns && boxOf([0, 0, w, 1]).width < min.width) w++;
  while (min && h < rows && boxOf([0, 0, 1, h]).height < min.height) h++;
  return [Math.min(w, columns), Math.min(h, rows)];
}

/**
 * Where a widget would lie on this page, in its usual size or else the largest there is room for. Undefined: nowhere, also when the whole
 * page is too small for it.
 */
export function roomOn(asks: Asks, desk: BoxOf, page: Page, widget: string): At | undefined {
  const fits = (w: number, h: number) => hasLeast(asks, desk, widget, [0, 0, w, h]);
  const at = roomFor(asks.screen, page, usualSize(asks, desk, widget), fits);
  return at && fits(at[2], at[3]) ? at : undefined;
}

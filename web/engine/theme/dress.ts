// How a stage puts a theme on: its sheet, those of the cards that differ from it, and what it draws on them.
import { useEffect, useLayoutEffect, useMemo } from "react";
import type { Card, CardLook, Page, Pinned, Screen, Widget } from "../../formats/types";
import { freeInside, freeRound, type Item, type Size } from "../grid/place";
import { own as ownOf } from "../own";
import { type Shared, WORN } from "../scope";
import { engineSheet } from "../sheet";
import { backOf } from "./back";
import type { Palette } from "./colors";
import { groundOf, type Tones } from "./ground";
import { chosenOn, hasFrame, type Padded, padded, type ShapedLook, shapedBox, shapedLook } from "./look";
import { type Dressable, type Dressables, Painter } from "./painter";
import { cardSheet, type Grounds, groundOn, groundsOn, isSolid, surfaced } from "./sheet";
import type { Outfit } from "./wardrobe";
import type { Whole } from "./whole";

type Dressed = ReturnType<typeof useDress>;

/** What a theme that draws on the cards has to know of them: their names, how near they are to each other, and their own colours. */
export function dressablesOf(
  items: Item[],
  widgets: Record<string, Widget>,
  dress: Dressed,
  page: Size = NO_SIZE,
): Dressables {
  const boxes = items.map(({ box }) => box);
  const free = freeRound(boxes, page);
  const cards = items.map(({ card }, i): [string, Dressable] => {
    const name = card.title || ownOf(widgets, card.widget ?? "")?.title || "";
    return [card.id, { name, free: free[i], palette: dress.palettes.get(card.id), look: dress.looks.get(card.id) }];
  });
  return { cards: new Map(cards), inside: freeInside(boxes, page), page };
}
const corneredBy = ({ style }: Pinned): CardLook | undefined =>
  style?.corners === undefined ? undefined : { corners: style.corners };
const NO_SIZE: Size = { width: 0, height: 0 };

/** Whether nothing is seen through a card so solid, in any of its states. */
const isCovering = ({ styles, palette }: Whole, opacity = 100) =>
  opacity >= 100 &&
  [...styles].every(([key, { box }]) => key.split(":")[0] !== "card" || !box?.fill || isSolid(box.fill, palette));

/** What the look of a card of this size leaves free at its edge. */
function padOf(whole: Whole, { look, surface }: { look: ShapedLook; surface: Card["surface"] }, size: Size) {
  const style = whole.styles.get("card") ?? {};
  const box = shapedBox(surfaced(style, surface).box ?? {}, "card", chosenOn(whole, look, surface));
  return padded(style.box ?? {}, box, { look, size, isFramed: !look.isCapsule && hasFrame(whole, surface) });
}

/** The sheet of each card that has something of its own beside the theme's, by its number, and all of those. */
export function useDress(
  items: Item[],
  { screen, shown, tones }: { screen?: Screen; shown?: Page; tones?: Tones },
  outfit: Outfit | undefined,
) {
  return useMemo(() => {
    const [dresses, sheets] = [new Map<string, number>(), new Set<CSSStyleSheet>()];
    const [said, palettes]: [string[], Map<string, Palette>] = [[], new Map()];
    const [looks, pads] = [new Map<string, ShapedLook>(), new Map<string, Padded>()];
    const grounds = new Map<string, () => Grounds>();
    if (!outfit) return { dresses, sheets, said, palettes, looks, pads, grounds };
    const page = groundOf(backOf(screen, shown), outfit.whole, tones);
    // What stands on a rail comes after it, and has no surface but that of the rail under it.
    let rail = page;
    for (const { card, box, spots, isOnRail, shape } of items) {
      // A rail has none, but its corners can be others: it is no card, and nothing is drawn on it.
      const { id, colors, surface, opacity: wanted = screen?.cards?.opacity } = card;
      const opacity = wanted === undefined ? undefined : Math.max(wanted, outfit.whole.least);
      const own = spots ? corneredBy(card as Pinned) : isOnRail ? undefined : shapedLook(card.look, shape);
      // Nobody sees what is blurred behind a solid card, and it costs as much.
      const look = own?.blur && isCovering(outfit.whole, opacity) ? { ...own, blur: undefined } : own;
      if (look) looks.set(card.id, look);
      const ground = isOnRail ? rail : page;
      let known: Grounds | undefined;
      grounds.set(id, () => {
        known ??= groundsOn(outfit.whole, { colors, surface, opacity }, ground);
        return known;
      });
      try {
        if (spots) rail = groundOn(outfit.whole, { colors, surface, opacity }, page);
        const pad = look && !spots && padOf(outfit.whole, { look, surface }, box);
        if (pad) pads.set(id, pad);
        const made = cardSheet({ ...outfit, ground }, { colors, surface, opacity, look });
        if (!made) continue;
        dresses.set(id, made.id);
        sheets.add(made.sheet);
        if (made.palette) palettes.set(id, made.palette);
        said.push(
          ...made.lost.map((name) => `The colour ${name} of the card ${id} isn't known here, so it is the theme's.`),
        );
      } catch (error) {
        // The others go on.
        said.push(`The card ${id} is as the theme has it, since its own look can't be drawn: ${error}`);
      }
    }
    return { dresses, sheets, said, palettes, looks, pads, grounds };
  }, [items, screen, shown, tones, outfit]);
}

/** Puts the theme on: one sheet that all cards share, and those of the cards that differ. No card is built again for it. */
export function useTheme(
  root: ShadowRoot | undefined,
  outfit: Outfit | undefined,
  { sheets: own, said, palettes, looks, grounds }: Pick<Dressed, "sheets" | "said" | "palettes" | "looks" | "grounds">,
  { shared, all, worn }: { shared?: Shared; all: Dressables; worn?: (outfit: Outfit) => void },
) {
  // What is drawn for the first time now reads it before the page is laid out.
  if (shared) Object.assign(shared.dress, { outfit, palettes, looks, grounds });
  const painter = useMemo(() => root && new Painter(root), [root]);
  useEffect(() => () => painter?.close(), [painter]);
  useLayoutEffect(() => {
    if (!root || !outfit || !shared) return;
    root.adoptedStyleSheets = [engineSheet(), outfit.sheet, ...own];
    // First what the elements draw, since a drawing says where its texts stand, and then the sizes.
    shared.readers.changed(WORN);
    shared.fitter.wears(outfit.shape);
  }, [root, outfit, own, shared]);
  useLayoutEffect(() => {
    if (outfit) painter?.wear(outfit, all);
  }, [painter, outfit, all]);
  useEffect(() => {
    if (!outfit) return;
    const lines = [...outfit.said, ...said];
    for (const line of lines) console.info(`${outfit.use}: ${line}`);
    worn?.({ ...outfit, said: lines });
  }, [outfit, said, worn]);
  return painter;
}

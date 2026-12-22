// The looks of a card as screens made up for them, each with only that card: what it would be with a preset, or in another arrangement.
import { useMemo } from "react";
import { place } from "../../../engine/grid/place.ts";
import type { Card, Screen, Widget } from "../../../formats/types.ts";
import { oneCard, wornOn } from "../../draw/one.ts";
import { useRested } from "../../draw/rested.ts";
import type { Drawn } from "../../form/pictures.tsx";
import { type Chosen, wear, wornOf } from "../../form/settings.ts";
import { inWords } from "../../form/words.ts";
import type { Editing } from "../editing.ts";
import { put } from "./changes.ts";

/** Only this card, in the px it has on its page. */
function alone(edit: Editing, card: Card): Screen {
  const { screen, page, drawn } = edit;
  const { widgets } = drawn.own;
  const box = place(screen, page, screen.size, { widgets }).find((one) => one.card.id === card.id)?.box;
  const { width = 1, height = 1 } = box ?? {};
  return oneCard(wornOn(edit), card, width, height);
}

const STANDARD = "";
const withCard = (base: Screen, change: (card: Card) => Card): Screen => {
  const [page] = base.pages;
  return { ...base, pages: [{ ...page, cards: page.cards.map(change) }] };
};

export interface Looks {
  /** Its presets, and how it is without one. Empty: it has none. */
  presets: Drawn[];
  /** Its arrangements, and the one that is picked by itself. */
  layouts: Drawn[];
  /** The preset that is on. */
  worn: string;
}

export function useLooks(edit: Editing, card: Card, widget: Widget | undefined): Looks {
  const base = useRested(alone(edit, card));
  const { settings = [], presets = [], layouts = {} } = widget ?? {};
  const drawn = useMemo(() => {
    const [own] = base.pages[0].cards;
    const chosen = own.settings as Chosen | undefined;
    const looks = [undefined, ...presets].map((preset) => ({
      id: preset?.id ?? STANDARD,
      title: preset?.title ?? "Standard",
      screen: withCard(base, (one) => put(one, "settings", wear(settings, presets, preset, chosen))),
    }));
    const others = [undefined, ...Object.keys(layouts)].map((layout) => ({
      id: layout ?? STANDARD,
      title: layout ? inWords(layout) : "By itself",
      screen: withCard(base, (one) => put(one, "layout", layout)),
    }));
    return { presets: presets.length > 0 ? looks : [], layouts: others.length > 1 ? others : [] };
  }, [base, settings, presets, layouts]);
  const worn = wornOf(settings, presets, card.settings as Chosen | undefined)?.id ?? STANDARD;
  return { ...drawn, worn };
}

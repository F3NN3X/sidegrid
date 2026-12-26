// The settings and the look of a card, for another one of the same widget. Pure.
import { own } from "../../../engine/own.ts";
import type { Card, Screen, Setting, Widget } from "../../../formats/types.ts";
import type { Change } from "../../files/document.ts";
import { put as putField } from "../../files/fields.ts";
import { type Chosen, fits, put } from "../../form/settings.ts";
import { onCards } from "./changes.ts";

const LOOK = [
  "layout",
  "colors",
  "surface",
  "opacity",
  "look",
  "backdrop",
  "scale",
  "hide",
  "overflow",
  "effects",
] as const satisfies (keyof Card)[];
/** What it shows, and what that is called. */
const CONTENT = ["title", "icon", "connection", "connections", "values"] as const satisfies (keyof Card)[];
const SAYS_WHAT: readonly Setting["type"][] = ["value", "values", "list", "picture", "text", "icon"];

/** Whether a setting says what is shown, and not how. */
export const saysWhat = (setting: Setting) =>
  SAYS_WHAT.includes(setting.type) || (setting.type === "choice" && setting.from !== undefined);

/**
 * `to` with the settings and the look of `from`. What it shows stays, unless that is asked for too, and so do its place and what a touch
 * does. In a list that is copied, what a touch of an item does is part of what it shows. A setting that the widget hasn't got, or not in
 * this kind, isn't one that both have.
 */
export function like(from: Card, to: Card, widget: Widget, hasContent: boolean): Card {
  let settings = to.settings as Chosen | undefined;
  for (const setting of widget.settings ?? []) {
    if (setting.type === "action") continue;
    const value = own(from.settings as Chosen | undefined, setting.id);
    if ((hasContent || !saysWhat(setting)) && fits(setting, value)) settings = put(settings, setting, value);
  }
  let next = putField(to, "settings", settings as Card["settings"]);
  const keys: (keyof Card)[] = hasContent ? [...LOOK, ...CONTENT] : [...LOOK];
  for (const key of keys) next = putField(next, key, from[key]);
  return next;
}

/** One step for all of them. The card it is taken from is looked at when it is done. */
export const makeLike =
  (from: string, ids: readonly string[], widget: Widget, hasContent: boolean): Change<Screen> =>
  (doc) => {
    const all = doc.pages.flatMap(({ cards }) => cards);
    const card = all.find(({ id }) => id === from);
    return card && onCards(ids, (one) => (one.widget === card.widget ? like(card, one, widget, hasContent) : one))(doc);
  };

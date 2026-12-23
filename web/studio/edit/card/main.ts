// The value a card is mostly about: the first number that is drawn on it.
import type { Box } from "../../../engine/grid/place.ts";
import { own } from "../../../engine/own.ts";
import { Known } from "../../../engine/values/known.ts";
import { Names } from "../../../engine/values/names.ts";
import { type Look, Readers } from "../../../engine/values/readers.ts";
import type { Info } from "../../../engine/values/reading.ts";
import { shownOn as several } from "../../../engine/values/several.ts";
import type { Card, Widget } from "../../../formats/types.ts";
import { clock } from "../../../screen/source.ts";
import { type Chosen, nowOf } from "../../form/settings.ts";
import { theLive } from "../../live.ts";
import type { Editing } from "../editing.ts";
import { boxOf } from "../pinned/items.ts";
import { shownOn } from "./values.ts";

/** Left on Auto, the card is about whichever does the work, and so is the alert: `cpu.load`, and not the load of one processor by its id. */
function unpinned(name: string, { settings = [] }: Widget, chosen: Chosen | undefined): string {
  return settings.reduce((raw, setting) => {
    if (setting.type !== "choice" || !setting.from || typeof setting.auto !== "string") return raw;
    if (nowOf(setting, chosen) !== "auto") return raw;
    return raw.replace(`${setting.from}.{set.${setting.id}}.`, setting.auto.replace(/id$/, ""));
  }, name);
}

/** What means something only on the card: an item of a list, a setting, or what the widget remembers. `this`: of several connections at once. */
const ONLY_HERE = /^(item|up|n|set|my|this|connections)(\.|$)/;

/** The first number that is a value of its own, by its whole name. What only a list has is passed over: it is of each of its items. */
export function mainOf(card: Card, widget: Widget, box: Box, names: Names, look: Look): string | undefined {
  for (const { name } of shownOn(card, widget, box, names, look)) {
    if (ONLY_HERE.test(name) && !name.startsWith("this.")) continue;
    const whole = names.whole(unpinned(name, widget, card.settings as Chosen | undefined))(look);
    // A part of it that nobody knows leaves a gap.
    if (ONLY_HERE.test(whole) || whole.split(".").includes("")) continue;
    const info = names.about(whole);
    if (info && (info.type ?? "number") === "number") return whole;
  }
  return undefined;
}

/** Its whole name, as an alert has it. Undefined: there is no number on the card that has one. */
export function mainValue({ drawn, screen, page }: Editing, card: Card): string | undefined {
  const { widgets, connections = [], values } = drawn.own;
  const widget = own(widgets, card.widget) as Widget | undefined;
  const box = boxOf(screen, page, widgets, card.id);
  if (!widget || !box) return undefined;
  const infos = new Known(new Map(drawn.known.map((one) => [one.id, one as Info])), values);
  const names = Names.of(card, widget, infos, new Map(Object.entries(widget.my ?? {})), {
    several: several(card, connections, widget.source),
  });
  const readers = new Readers(theLive(), clock);
  try {
    return readers.once((look) => mainOf(card, widget, box, names, look));
  } finally {
    readers.close();
  }
}

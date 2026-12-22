// What is put on the page: a widget as it comes, or one with a value in it. And what a value does on a card that takes it.
import type { Card } from "../../../formats/types.ts";
import type { Chosen } from "../../form/settings.ts";
import type { Found } from "../../pick/value/found.ts";
import type { Thing as Widget } from "../../pick/widget/thing.ts";
import { onCard, put } from "../card/changes.ts";
import type { Editing } from "../editing.ts";
import { titleOf } from "../editing.ts";
import { takes, widgetFor } from "./takes.ts";

/** `value`: the one it was made for. */
export interface Thing extends Widget {
  value?: Found;
}

/** Whether it can be on the page: the widget for it takes it. */
export const canBeOn = ({ around }: Pick<Editing, "around">, value: Found): boolean =>
  takes(around.widgets.get(widgetFor(value))?.doc, undefined, value) !== undefined;

export function ofValue({ around }: Pick<Editing, "around">, value: Found): Thing {
  const widget = widgetFor(value);
  const taken = takes(around.widgets.get(widget)?.doc, undefined, value);
  // Without any it shows this value by itself.
  const settings = taken && "settings" in taken ? (taken.settings as Card["settings"]) : undefined;
  return { widget, title: value.label, settings, value };
}

const takenBy = ({ around }: Pick<Editing, "around">, card: Card, value: Found) =>
  takes(around.widgets.get(card.widget)?.doc, card.settings as Chosen | undefined, value);

/** What letting a value go on a card does there, in words. */
export function intoCard(edit: Editing, card: Card, value: Found, nameOf: (value: string) => string) {
  const taken = takenBy(edit, card, value);
  if (!taken || "why" in taken) return taken;
  if (taken.has !== undefined) return { does: `${value.label} instead of ${nameOf(taken.has)}` };
  return { does: `${value.label} goes into ${titleOf(card, edit)}` };
}

/** Undefined when the card doesn't take it any more. */
export const putInto = (edit: Editing, card: string, value: Found) =>
  onCard(card, (now) => {
    const taken = takenBy(edit, now, value);
    return taken && "settings" in taken ? put(now, "settings", taken.settings as Card["settings"]) : undefined;
  });

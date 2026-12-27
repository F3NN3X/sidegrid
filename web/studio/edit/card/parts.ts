// The parts of a widget that its card can leave out: those that the arrangement it has now draws. Pure.
import { arrange } from "../../../engine/arrange.ts";
import { hiding } from "../../../engine/hidden.ts";
import { type Get, holds, namesIn } from "../../../engine/logic/condition.ts";
import { filled } from "../../../engine/logic/filled.ts";
import type { Names } from "../../../engine/values/names.ts";
import type { Look } from "../../../engine/values/readers.ts";
import type { Card, Condition, Widget } from "../../../formats/types.ts";
import { LISTS } from "./values.ts";

export interface Part {
  title: string;
  /** All that go by this name on the card. */
  ids: readonly string[];
  isShown: boolean;
}

export interface Parts {
  parts: Part[];
  /** What is left out and isn't anywhere in the widget any more. */
  gone: string[];
  /** It has a list that can be longer than there is room for. */
  hasList: boolean;
}

/** Every object in a widget's file, but not what a condition keeps out. */
function* objects(node: unknown, isThere: (when: Condition) => boolean): Generator<Record<string, unknown>> {
  if (!node || typeof node !== "object") return;
  if (!Array.isArray(node)) {
    const { if: when } = node as { if?: Condition };
    if (when !== undefined && !isThere(when)) return;
    yield node as Record<string, unknown>;
  }
  for (const one of Object.values(node)) yield* objects(one, isThere);
}

function idsIn(node: unknown, isThere: (when: Condition) => boolean): Map<string, Set<string>> {
  const all = new Map<string, Set<string>>();
  for (const { id, optional } of objects(node, isThere))
    if (typeof id === "string" && typeof optional === "string")
      all.set(optional, (all.get(optional) ?? new Set()).add(id));
  return all;
}

const always = () => true;

/** `box` is how large the card is. What only a value keeps out can come at any time, so it is among them. What a setting keeps out isn't. */
export function partsOn(
  card: Card,
  widget: Widget | undefined,
  box: { width: number; height: number },
  names: Names,
  look: Look,
): Parts {
  if (!widget) return { parts: [], gone: [...(card.hide ?? [])], hasList: false };
  const get: Get = (name) => names.get(names.whole(name)(look), look);
  const isThere = (when: Condition) => {
    try {
      const all = namesIn(when);
      if (all.length === 0 || !all.every((name) => name.startsWith("set.") && !name.includes("{"))) return true;
      return holds(
        filled(when, (text) => names.whole(text)(look), get),
        get,
      );
    } catch {
      // Of a newer version, in a form that can't be looked through.
      return true;
    }
  };
  // What a script draws is only known on the card itself.
  const drawn = widget.script ? undefined : arrange(widget, card, box, names, look)?.spec;
  const view = drawn ?? [widget.view, widget.layouts];
  const everywhere = idsIn([widget.view, widget.layouts], always);
  const here = idsIn(view, isThere);
  // What a press on the card opens is the same in each arrangement.
  for (const [title, ids] of idsIn(widget.details, isThere)) if (!everywhere.has(title)) here.set(title, ids);
  const known = new Set([...everywhere.values(), ...idsIn(widget.details, always).values()].flatMap((ids) => [...ids]));
  const hidden = new Set(hiding(widget, card).hide);
  return {
    parts: [...here].map(([title, ids]) => ({
      title,
      ids: [...new Set([...ids, ...(everywhere.get(title) ?? [])])],
      isShown: ![...ids].some((id) => hidden.has(id)),
    })),
    gone: (card.hide ?? []).filter((id) => !known.has(id)),
    hasList: [...objects(view, isThere)].some((one) => LISTS.some((kind) => kind in one)),
  };
}

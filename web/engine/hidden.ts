// What a card hides, in all of its widget's arrangements. A part is known by its optional name as well: where an arrangement has another id
// for the same part, as some do, what was hidden in one stays hidden in the others.
import type { Widget } from "../formats/types";
import type { Placed } from "./values/names";

/** The ids each optional name has, anywhere in it. */
function idsIn(spec: unknown, all = new Map<string, Set<string>>()): Map<string, Set<string>> {
  if (typeof spec !== "object" || spec === null) return all;
  const { id, optional } = spec as { id?: unknown; optional?: unknown };
  if (typeof id === "string" && typeof optional === "string")
    all.set(optional, (all.get(optional) ?? new Set()).add(id));
  for (const part of Object.values(spec)) idsIn(part, all);
  return all;
}

/** The card, and hidden on it also what is the same part by another id. */
export function hiding({ view, layouts }: Widget, card: Placed): Placed {
  const { hide } = card;
  if (!hide || hide.length === 0) return card;
  const same = [...idsIn([view, layouts]).values()].filter((ids) => hide.some((id) => ids.has(id)));
  return { ...card, hide: [...new Set([...hide, ...same.flatMap((ids) => [...ids])])] };
}

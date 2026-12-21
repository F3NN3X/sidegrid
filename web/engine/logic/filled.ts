import type { Condition } from "../../formats/types";

/** A condition with what it compares with filled in: { "value": "item.key", "not": "{set.hide}" }. */
export function filled(when: Condition, fill: (text: string) => string): Condition {
  if (typeof when === "string") return when;
  if ("all" in when) return { all: when.all.map((one) => filled(one, fill)) } as Condition;
  if ("any" in when) return { any: when.any.map((one) => filled(one, fill)) } as Condition;
  const { is, not } = when;
  const one = <T>(what: T): T => (typeof what === "string" && /^\{[^{}]+\}$/.test(what) ? (fill(what) as T) : what);
  const all = <T>(what: T): T => (Array.isArray(what) ? (what.map(one) as T) : one(what));
  return { ...when, ...(is !== undefined && { is: all(is) }), ...(not !== undefined && { not: all(not) }) };
}

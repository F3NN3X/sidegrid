import type { Condition } from "../../formats/types";
import type { Get } from "./condition";

/**
 * A condition with what it compares with filled in: { "value": "item.key", "not": "{set.hide}" }. A setting with several choices is each
 * of them.
 */
export function filled(when: Condition, fill: (text: string) => string, get: Get): Condition {
  if (typeof when === "string") return when;
  if ("all" in when) return { all: when.all.map((one) => filled(one, fill, get)) } as Condition;
  if ("any" in when) return { any: when.any.map((one) => filled(one, fill, get)) } as Condition;
  const { is, not, has } = when;
  const one = <T>(what: T): T | T[] => {
    if (typeof what !== "string" || !/^\{[^{}]+\}$/.test(what)) return what;
    const several = get(what.slice(1, -1));
    return Array.isArray(several) ? several : (fill(what) as T);
  };
  const all = <T>(what: T): T => (Array.isArray(what) ? (what.flatMap(one) as T) : (one(what) as T));
  return {
    ...when,
    ...(is !== undefined && { is: all(is) }),
    ...(not !== undefined && { not: all(not) }),
    ...(has !== undefined && { has: one(has) as typeof has }),
  };
}

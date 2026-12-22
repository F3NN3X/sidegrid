// What can be done with the rules of a screen. Each finds its rule by id, also when somebody else changed the others.
import type { Rule, Screen } from "../../../formats/types.ts";
import type { Change } from "../../files/document.ts";

/** As many as a screen can have. */
export const MOST_RULES = 100;

/** The last one, so none that is there comes later for it. */
export const addRule =
  (rule: Omit<Rule, "id">): Change<Screen> =>
  (doc) => {
    const { rules = [] } = doc;
    if (rules.length >= MOST_RULES || !doc.pages.some(({ id }) => id === rule.page)) return undefined;
    let n = rules.length + 1;
    while (rules.some(({ id }) => id === `rule-${n}`)) n++;
    return { ...doc, rules: [...rules, { id: `rule-${n}`, ...rule }] };
  };

/** Undefined from `change`: there is nothing left to change. */
export const onRule =
  (id: string, change: (rule: Rule) => Rule | undefined): Change<Screen> =>
  (doc) => {
    const at = doc.rules?.findIndex((rule) => rule.id === id) ?? -1;
    const next = doc.rules?.[at] && change(doc.rules[at]);
    return next && { ...doc, rules: doc.rules?.with(at, next) };
  };

export const removeRule =
  (id: string): Change<Screen> =>
  (doc) =>
    doc.rules?.some((rule) => rule.id === id)
      ? { ...doc, rules: doc.rules.filter((rule) => rule.id !== id) }
      : undefined;

/** Before that one, or behind all. When that one is gone, it stays where it is. */
export const orderRule =
  (id: string, before: string | undefined): Change<Screen> =>
  (doc) => {
    const { rules = [] } = doc;
    const rule = rules.find((one) => one.id === id);
    if (!rule || (before !== undefined && !rules.some((one) => one.id === before))) return undefined;
    if (before === id) return doc;
    const others = rules.filter((one) => one !== rule);
    const at = others.findIndex((one) => one.id === before);
    return { ...doc, rules: others.toSpliced(at < 0 ? others.length : at, 0, rule) };
  };

/** One place up or down in the whole list. */
export const stepRule =
  (id: string, by: 1 | -1): Change<Screen> =>
  (doc) => {
    const { rules = [] } = doc;
    const at = rules.findIndex((one) => one.id === id);
    if (at < 0) return undefined;
    if (!rules[at + by]) return doc;
    return orderRule(id, rules[by < 0 ? at - 1 : at + 2]?.id)(doc);
  };

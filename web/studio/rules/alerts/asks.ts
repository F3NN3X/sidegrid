// What an alert waits for: which of its values is drawn, where its limits are, and what `{alert.value}` stands for. Pure.
import { namesIn } from "../../../engine/logic/condition.ts";
import type { Alert, Comparison, Condition } from "../../../formats/types.ts";
import { asked, groupOf } from "../../pick/condition/sentence.ts";

const namesOf = (condition: Condition): string[] => {
  try {
    return namesIn(condition).filter((name) => typeof name === "string");
  } catch {
    // Of a newer version, in a form that can't be looked through.
    return [];
  }
};

export const valuesOf = ({ when, until }: Pick<Alert, "when" | "until">) => [
  ...new Set([when, until].flatMap((one) => (one === undefined ? [] : namesOf(one)))),
];

/** Each comparison in it, however deep. */
function comparisons(condition: Condition | undefined): Comparison[] {
  const group = groupOf(condition);
  if (group) return group.parts.flatMap(comparisons);
  return typeof condition === "object" && "value" in condition ? [condition as Comparison] : [];
}

/** One that is still to be chosen is none yet. */
const isNumber = (one: unknown): one is number => typeof one === "number" && !Number.isNaN(one);
const limitsIn = (of: string, condition: Condition | undefined) => [
  ...new Set(
    comparisons(condition).flatMap(({ value, above, below }) => (value === of ? [above, below].filter(isNumber) : [])),
  ),
];

/** The value to draw, with the numbers it is held against: where the alert begins, and where it is over. The first with a limit wins. */
export function drawnOf({ when, until }: Pick<Alert, "when" | "until">) {
  if (when === undefined) return undefined;
  const names = namesOf(when);
  const value = names.find((name) => limitsIn(name, when).length > 0) ?? names[0];
  return value === undefined ? undefined : { value, begins: limitsIn(value, when), ends: limitsIn(value, until) };
}

/** What `{alert.value}` stands for, as the server has it: the first that is a number now, else the first that is known, else the first. */
export function meantOf({ when }: Pick<Alert, "when">, get: (name: string) => unknown): string | undefined {
  const names = when === undefined ? [] : namesOf(when);
  return (
    names.find((name) => isNumber(get(name))) ??
    names.find((name) => get(name) !== undefined && get(name) !== null) ??
    names[0]
  );
}

/** Whether it is about something that is only true for a moment. */
export const isMoment = ({ when }: Pick<Alert, "when">) => comparisons(when).some(({ changes }) => changes);

/** The other limit to begin with, so it doesn't go on and off round one number. Undefined: it isn't held against one number alone. */
export function otherLimit(when: Condition | undefined): Condition | undefined {
  const is = asked(when)?.ask;
  if (is !== "above" && is !== "below") return undefined;
  const { value, [is]: limit } = when as Comparison;
  if (!isNumber(limit)) return undefined;
  // A twentieth of it away, and as round as it was.
  const step = Number.isInteger(limit) ? 1 : 0.1;
  const away = Math.max(step, Math.round(Math.abs(limit) / 20 / step) * step);
  const next = Number((is === "above" ? limit - away : limit + away).toFixed(3));
  return (is === "above" ? { value, below: next } : { value, above: next }) as Condition;
}

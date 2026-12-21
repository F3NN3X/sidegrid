// Whether a condition holds, and which names it reads. Pure: the values come in as a lookup, and so does what they were at the last
// look, for `changes`. The same cases (tests/cases/conditions.json) hold crates/sidegrid-logic to the same answers.
import type { Bound, Condition, ConditionOneOrMore, ConditionScalar } from "../../formats/types";

/** A value by name: undefined or null when it isn't known. */
export type Get = (name: string) => unknown;

const known = (value: unknown): unknown => (value === null ? undefined : value);

function truthy(value: unknown): boolean {
  if (value === undefined || value === null) return false;
  if (typeof value === "number") return value !== 0 && !Number.isNaN(value);
  if (typeof value === "string") return value !== "";
  if (Array.isArray(value)) return value.length > 0;
  return value !== false;
}

function same(a: unknown, b: unknown): boolean {
  if (Array.isArray(a) || Array.isArray(b)) {
    return Array.isArray(a) && Array.isArray(b) && a.length === b.length && a.every((item, i) => same(item, b[i]));
  }
  if (a && b && typeof a === "object" && typeof b === "object") {
    const x = a as Record<string, unknown>;
    const y = b as Record<string, unknown>;
    const keys = Object.keys(x);
    return keys.length === Object.keys(y).length && keys.every((key) => key in y && same(x[key], y[key]));
  }
  return a === b;
}

function text(value: unknown): string | undefined {
  if (typeof value === "string") return value;
  if (typeof value === "number") return String(value);
  return undefined;
}

/** The text or the list contains the needle, upper and lower case alike. A list is looked at by its rows' texts. */
function contains(value: unknown, needle: string): boolean {
  const lower = needle.toLowerCase();
  const inText = (v: unknown) => text(v)?.toLowerCase().includes(lower) ?? false;
  if (Array.isArray(value)) {
    return value.some((row) =>
      row && typeof row === "object" && !Array.isArray(row) ? Object.values(row).some(inText) : inText(row),
    );
  }
  return typeof value === "string" && inText(value);
}

const listOf = (items: ConditionOneOrMore): ConditionScalar[] => (Array.isArray(items) ? items : [items]);

function number(bound: Bound, get: Get): number | undefined {
  const value = typeof bound === "number" ? bound : bound === "auto" ? undefined : known(get(bound));
  return typeof value === "number" ? value : undefined;
}

/** Whether the condition holds. `before` is what the values were at the last look: without it nothing has changed. */
export function holds(condition: Condition, get: Get, before?: Get): boolean {
  if (typeof condition === "string") {
    const negated = condition.startsWith("!");
    return truthy(known(get(negated ? condition.slice(1) : condition))) !== negated;
  }
  if ("all" in condition) return condition.all.every((part) => holds(part, get, before));
  if ("any" in condition) return condition.any.some((part) => holds(part, get, before));

  const value = known(get(condition.value));
  const tests = [condition.is, condition.not, condition.above, condition.below, condition.has].some(
    (t) => t !== undefined,
  );
  const testsAnything = tests || condition.changes === true;
  // What nobody knows sets nothing off: only "missing" is true then, and only when nothing else is asked.
  if (value === undefined) return condition.missing === true && !testsAnything;
  if (condition.missing === true) return false;
  if (condition.is !== undefined && !listOf(condition.is).some((one) => one === value)) return false;
  if (condition.not !== undefined && listOf(condition.not).some((one) => one === value)) return false;
  if (condition.above !== undefined) {
    const bound = number(condition.above, get);
    if (typeof value !== "number" || bound === undefined || !(value > bound)) return false;
  }
  if (condition.below !== undefined) {
    const bound = number(condition.below, get);
    if (typeof value !== "number" || bound === undefined || !(value < bound)) return false;
  }
  if (condition.has !== undefined && !contains(value, String(condition.has))) return false;
  if (condition.changes === true) {
    const last = before ? known(before(condition.value)) : undefined;
    if (last === undefined || same(value, last)) return false;
  }
  return testsAnything || truthy(value);
}

/** The names a condition reads, once each, in the order they are met. */
export function namesIn(condition: Condition): string[] {
  const names: string[] = [];
  const add = (name: string) => {
    if (!names.includes(name)) names.push(name);
  };
  const walk = (part: Condition) => {
    if (typeof part === "string") add(part.startsWith("!") ? part.slice(1) : part);
    else if ("all" in part) part.all.forEach(walk);
    else if ("any" in part) part.any.forEach(walk);
    else {
      add(part.value);
      for (const bound of [part.above, part.below]) {
        if (typeof bound === "string" && bound !== "auto") add(bound);
      }
    }
  };
  walk(condition);
  return names;
}

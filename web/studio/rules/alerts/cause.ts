// What makes an alert true, and what it says of that when nobody wrote it a text. The server says it on the displays: the same cases
// (tests/cases/causes.json) hold crates/sidegrid-logic/src/cause.rs to the same answers. Pure.
import { type Get, holds, namesIn } from "../../../engine/logic/condition.ts";
import type { Condition } from "../../../formats/types.ts";

/** How many causes the island names. Of the others it says how many there are. */
const SHORT = 2;
const BETWEEN = " · ";
const VALUE = "alert.value";

/** What people call a value, and what its number is in. */
export interface Called {
  label?: string;
  /** For where there is little room. None when the user calls the value something else. */
  short?: string;
  icon?: string;
  unit?: string;
}

interface Cause {
  name: string;
  /** Limit and change: what it is now says something. State: its name does. */
  asks: "limit" | "change" | "state";
  /** It only has to be so beside a limit, as in "while a game runs": nothing is wrong with it. */
  isAside: boolean;
}

function walk(condition: Condition, counts: (part: Condition) => boolean): Cause[] {
  if (typeof condition === "string") return [{ name: condition.replace(/^!/, ""), asks: "state", isAside: false }];
  if ("value" in condition) {
    const { value: name, above, below, changes } = condition;
    const asks = above !== undefined || below !== undefined ? "limit" : changes ? "change" : "state";
    return [{ name, asks, isAside: false }];
  }
  const parts = ("all" in condition ? condition.all : condition.any) as Condition[];
  const found: Cause[] = [];
  for (const cause of parts.filter(counts).flatMap((part) => walk(part, counts))) {
    const known = found.find(({ name }) => name === cause.name);
    if (!known) found.push(cause);
    else if (cause.asks === "limit") known.asks = "limit";
  }
  if ("all" in condition && found.some(({ asks }) => asks === "limit"))
    for (const cause of found) cause.isAside ||= cause.asks === "state";
  return found;
}

export interface Said {
  /** Under its title. */
  text: string;
  /** Where its title isn't: on the island. */
  brief: string;
  icon?: string;
  /** Without any number. Only when it is about several values and says itself which. */
  names?: string;
}

const plain = (text: string) => text.replaceAll("{", "(").replaceAll("}", ")");
const piece = (name: string, format = "") => `{${name}${format}}`;
const isKnown = (value: unknown) => value !== undefined && value !== null;
const isNumber = (value: unknown) => typeof value === "number" && !Number.isNaN(value);
const OF_UNIT: Record<string, string> = { "°C": "heat", rpm: "fan", W: "bolt" };

export function sayOf(
  { title, text, when }: { title: string; text?: string; when: Condition },
  get: Get,
  called: (name: string) => Called,
  before?: Get,
): Said {
  const now = holds(when, get, before) ? walk(when, (part) => holds(part, get, before)) : [];
  const watched = walk(when, () => true);
  const wrong = now.filter(({ isAside }) => !isAside);
  const read = namesIn(when);
  const has = (name: string) => isNumber(get(name));
  const meant =
    [...wrong, ...now].map(({ name }) => name).find(has) ??
    read.find(has) ??
    read.find((name) => isKnown(get(name))) ??
    read[0] ??
    "";
  const about = wrong.length > 0 ? wrong : watched.filter(({ name }) => name === meant);

  const long = (name: string) => called(name).label ?? name;
  const short = (name: string) => called(name).short ?? long(name);
  const isTwice = (of: typeof long, name: string) => about.filter((one) => of(one.name) === of(name)).length > 1;
  const wordOf = (name: string) => {
    if (!isTwice(short, name)) return plain(short(name));
    const label = long(name);
    if (!isTwice(long, name)) return plain(label);
    // The number stays the same whatever else is wrong.
    const at = watched.filter((one) => long(one.name) === label).findIndex((one) => one.name === name);
    return plain(`${label} (${at + 1})`);
  };
  const list = (most: number, format?: string) =>
    [
      ...about
        .slice(0, most)
        .map(({ name, asks }) => (asks === "state" ? wordOf(name) : `${wordOf(name)} ${piece(name, format)}`)),
      ...(about.length > most ? [`+${about.length - most}`] : []),
    ].join(BETWEEN);
  const [first] = about;
  const { icon = OF_UNIT[called(first?.name ?? "").unit ?? ""] } = called(first?.name ?? "");
  const withTitle = (words: string) => `${plain(title)}${BETWEEN}${words}`;

  const [, own, format] = /^\s*\{([^\s{}:]+)(:[^\s{}]*)?\}\s*$/.exec(text ?? "") ?? [];
  if (text !== undefined && own !== VALUE) {
    const filled = (most: number) =>
      text.replace(/\{([\w.]+)(:[^{}]*)?\}/g, (all, name: string, how?: string) => {
        if (name === "alert.title") return title;
        if (name === VALUE) return piece(meant, how);
        return name === "alert.cause" ? list(most, how) : all;
      });
    // Only a value, such as 87 °C, says nothing where its title isn't.
    const isValue = own !== undefined && !own.startsWith("alert.");
    const whole = filled(Number.POSITIVE_INFINITY);
    return { text: whole, brief: isValue ? withTitle(whole) : filled(SHORT), icon };
  }
  if (watched.filter(({ isAside }) => !isAside).length > 1) {
    const names = about.map(({ name }) => wordOf(name)).join(BETWEEN);
    return { text: list(Number.POSITIVE_INFINITY, format), brief: list(SHORT, format), icon, names };
  }
  const asks = first?.asks ?? "state";
  const isSaid = text !== undefined;
  const value = piece(meant, format);
  return {
    text: isSaid || asks === "limit" ? value : title,
    brief: asks === "limit" || (asks === "change" && isSaid) ? withTitle(value) : title,
    icon,
  };
}

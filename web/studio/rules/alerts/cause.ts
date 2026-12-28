// What makes an alert true, and what it says of that when nobody wrote it a text. The server says it on the displays: the same cases
// (tests/cases/causes.json) hold crates/sidegrid-logic/src/cause.rs to the same answers. Pure.
import { type Get, holds, namesIn } from "../../../engine/logic/condition.ts";
import type { Comparison, Condition } from "../../../formats/types.ts";
import { denied, wordsOf } from "../../pick/condition/sentence.ts";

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
  /**
   * Limit and change: what it is now says something. State: its name does. Off: that says the opposite. Unsaid: it says nothing of it,
   * as when it is missing, and the alert's title has to.
   */
  asks: "limit" | "change" | "state" | "off" | "unsaid";
  /** It only has to be so beside a limit, as in "while a game runs": nothing is wrong with it. */
  isAside: boolean;
}

const isState = ({ asks }: Cause) => asks !== "limit" && asks !== "change";

/** What is asked of a value that is held against words, or against nothing. */
function stateOf({ is, not, missing }: Comparison): Cause["asks"] {
  if (missing) return "unsaid";
  const every = (against: unknown, fits: (one: unknown) => boolean) => [against].flat().every(fits);
  if (is !== undefined) return every(is, (one) => one === false) ? "off" : every(is, Boolean) ? "state" : "unsaid";
  if (not === undefined) return "state";
  return every(not, (one) => one === true) ? "off" : every(not, (one) => one === false) ? "state" : "unsaid";
}

function walk(condition: Condition, counts: (part: Condition) => boolean): Cause[] {
  if (typeof condition === "string")
    return [{ name: condition.replace(/^!/, ""), asks: condition.startsWith("!") ? "off" : "state", isAside: false }];
  if ("value" in condition) {
    const { value: name, above, below, changes } = condition;
    const asks = above !== undefined || below !== undefined ? "limit" : changes ? "change" : stateOf(condition);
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
    for (const cause of found) cause.isAside ||= isState(cause);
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

  // Its name would say what isn't so.
  const isUnsaid = ({ name, asks }: Cause) => asks === "unsaid" || (asks === "off" && typeof get(name) !== "boolean");
  const long = ({ name, asks }: Cause) => {
    const { label = name } = called(name);
    return asks === "off" ? (denied(label) ?? `${label}: ${wordsOf("off", "switch")}`) : label;
  };
  const short = (cause: Cause) => (cause.asks === "off" ? undefined : called(cause.name).short) ?? long(cause);
  const isTwice = (of: typeof long, cause: Cause) =>
    about.filter((one) => !isUnsaid(one) && of(one) === of(cause)).length > 1;
  const wordOf = (cause: Cause) => {
    if (!isTwice(short, cause)) return plain(short(cause));
    const label = long(cause);
    if (!isTwice(long, cause)) return plain(label);
    // The number stays the same whatever else is wrong.
    const at = watched.filter((one) => long(one) === label).findIndex(({ name }) => name === cause.name);
    return plain(`${label} (${at + 1})`);
  };
  /** One that has no words of its own is what the title is for. That isn't said twice, nor under itself. */
  const list = (most: number, format: string | undefined, isBrief: boolean) => {
    const unsaid = about.find(isUnsaid);
    const said = about.flatMap((cause) => {
      if (isUnsaid(cause)) return isBrief && cause === unsaid ? [plain(title)] : [];
      return [isState(cause) ? wordOf(cause) : `${wordOf(cause)} ${piece(cause.name, format)}`];
    });
    if (said.length === 0) return title;
    return [...said.slice(0, most), ...(said.length > most ? [`+${said.length - most}`] : [])].join(BETWEEN);
  };
  const [first] = about;
  const { icon = OF_UNIT[called(first?.name ?? "").unit ?? ""] } = called(first?.name ?? "");
  const withTitle = (words: string) => `${plain(title)}${BETWEEN}${words}`;

  const [, own, format] = /^\s*\{([^\s{}:]+)(:[^\s{}]*)?\}\s*$/.exec(text ?? "") ?? [];
  if (text !== undefined && own !== VALUE) {
    const filled = (most: number, isBrief: boolean) =>
      text.replace(/\{([\w.]+)(:[^{}]*)?\}/g, (all, name: string, how?: string) => {
        if (name === "alert.title") return title;
        if (name === VALUE) return piece(meant, how);
        return name === "alert.cause" ? list(most, how, isBrief) : all;
      });
    // Only a value, such as 87 °C, says nothing where its title isn't.
    const isValue = own !== undefined && !own.startsWith("alert.");
    const whole = filled(Number.POSITIVE_INFINITY, false);
    return { text: whole, brief: isValue ? withTitle(whole) : filled(SHORT, true), icon };
  }
  if (watched.filter(({ isAside }) => !isAside).length > 1) {
    const words = about.filter((cause) => !isUnsaid(cause)).map(wordOf);
    const names = words.length > 0 ? words.join(BETWEEN) : undefined;
    return { text: list(Number.POSITIVE_INFINITY, format, false), brief: list(SHORT, format, true), icon, names };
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

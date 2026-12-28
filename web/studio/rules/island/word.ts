// How a rule of the island stands, in words: what the server says of it, as people say it. Pure.
import type { Island, IslandRule, WireRules, WireRulesDisplay } from "../../../formats/types.ts";
import type { State as Color } from "../../../ui/dot.tsx";
import { same } from "../../files/parts.ts";
import { isMoment } from "../alerts/asks.ts";

interface One {
  color: Color;
  words: string;
  isShown?: boolean;
}
export interface Word {
  color: Color;
  /** One for each display, when they differ. */
  words: string[];
  isShown?: boolean;
  /** Nobody says one of its values, which Data sources can change. */
  lacks?: true;
}

/** Those that are empty most of the time although somebody reads them: that says nothing of their source. */
const OFTEN_EMPTY = [
  ...["steam.friend", "steam.friend.game", "wavelink.muted"],
  ...["calendar.next", "calendar.next.at", "calendar.next.near"],
  ...["countdown.next", "countdown.next.at", "countdown.over"],
];

interface Around {
  island: Island;
  stands: WireRules | undefined;
  is: string;
  /** The displays whose own settings have no island. */
  without: readonly string[];
  /** Whether what gives this value is set up and answers. */
  isRead: (value: string) => boolean;
  nameOf: (value: string) => string;
  timeOf: (at: number) => string;
}

/** Why it is on the island of this display, or what is in the way. */
function onDisplay(rule: IslandRule, { id, island: now }: WireRulesDisplay, not: string, around: Around): One {
  const { island, timeOf } = around;
  const own = now.rules.find(({ id }) => id === rule.id);
  const { shows } = now;
  if (shows?.from === "rule" && shows.id === rule.id) return { color: "ok", words: "Shown now", isShown: true };
  const last = own?.last === undefined ? "" : `. Last: ${timeOf(own.last)}`;
  if (own?.since === undefined) return { color: "none", words: `${not}${last}` };
  const but = (words: string): One => ({ color: "ok", words: `True now, but ${words}` });
  if (own.done) return { color: "none", words: `Still true, and was shown for its ${rule.seconds} seconds${last}` };
  if (around.without.includes(id)) return but("the island is switched off for this display");
  if (!now.on) return but("the page there has no island");
  if (now.hidden) return but("somebody has hidden the island there");
  if (own.at !== undefined && own.at > Date.now()) return but(`not for ${rule.for ?? 0} seconds yet`);
  if (shows?.from === "alert") return but("an alert comes first");
  const first = (island.rules ?? []).findIndex(({ id }) => id === shows?.id);
  return first < 0 ? but("it isn't there yet") : but(`rule ${first + 1} comes first`);
}

/** Undefined: nobody has said yet. */
export function wordOf(rule: IslandRule, around: Around): Word | undefined {
  const { island, stands, is, isRead, nameOf } = around;
  const one = (color: Color, words: string): Word => ({ color, words: [words] });
  if (rule.off) return one("none", "Off");
  if (island.off) return one("none", "The island is off");
  if (!stands) return undefined;
  const said = stands.island.find((one) => one.rule.id === rule.id);
  if (!said || !same(said.rule, rule))
    return is === "saved" || is === "saving" ? undefined : one("warn", "Not on the displays yet");
  if (said.never === "page") return one("warn", "Never true: it asks for something that only a widget knows");
  if (said.never) return one("warn", "Never true: Sidegrid can't read it. It can be of another version");
  const lacking = said.lacks?.find((value) => !OFTEN_EMPTY.includes(value) || !isRead(value));
  const lacks = lacking === undefined || said.holds ? undefined : true;
  const not = lacks
    ? `Not true now: nobody says what “${nameOf(lacking as string)}” is`
    : isMoment(rule)
      ? "Waits until it changes"
      : "Not true now";
  const on = stands.displays.filter(({ connections }) => connections > 0);
  if (on.length === 0)
    return said.holds ? one("ok", "True now, but no display shows this screen") : { ...one("none", not), lacks };
  const all = on.map((display) => ({ title: display.title, ...onDisplay(rule, display, not, around) }));
  const isSame = all.every(({ words }) => words === all[0]?.words);
  return {
    color: all.some(({ color }) => color === "ok") ? "ok" : "none",
    words: isSame ? [all[0]?.words ?? not] : all.map(({ title, words }) => `${title}: ${words}`),
    isShown: all.some(({ isShown }) => isShown),
    lacks,
  };
}

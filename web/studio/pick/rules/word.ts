// How a rule stands, in words: what the server says of it, as people say it. Pure.
import type { Rule, Screen, WireRules, WireRulesDisplay } from "../../../formats/types.ts";
import type { State as Color } from "../../../ui/dot.tsx";
import { same } from "../../files/parts.ts";

interface One {
  color: Color;
  words: string;
  isShown?: boolean;
}

export interface Word {
  color: Color;
  /** One for each display, when they differ. */
  words: string[];
  /** Its page is on a display because of it. */
  isShown?: boolean;
}

/** Why its page is on this display, or why it isn't. The first thing that is in the way is said. */
function onDisplay(
  rule: Rule,
  holds: boolean,
  display: WireRulesDisplay,
  { screen, not, timeOf }: { screen: Screen; not: string; timeOf: (at: number) => string },
): One {
  const { waits, holding } = display;
  const isTouched = waits !== undefined && waits > Date.now();
  if (display.rule === rule.id) {
    const shown = (words: string): One => ({ color: "ok", words, isShown: true });
    if (display.tried) return shown("Active beneath the preview");
    if (display.alert) return shown("Active beneath the alert page");
    if (holds) return shown("Shown now");
    if (display.locked) return shown("Still visible because the page is locked");
    if (isTouched) return shown(`Touch paused rules until ${timeOf(waits)}`);
    return shown("Shown now");
  }
  if (!holds) return { color: "none", words: not };
  const but = (words: string): One => ({ color: "ok", words: `True now, but ${words}` });
  if (display.fixed) return but("this display is set to show one page");
  if (display.off) return but("rules are switched off for this display");
  if (display.starts) return but("Sidegrid has just started and waits for its data sources");
  if (display.locked) return but("the page is locked there");
  // Before what the rule itself waits for: until then nothing comes of that.
  if (isTouched) return but(`somebody touched the display. Rules go on at ${timeOf(waits)}`);
  const held = holding.find(({ id }) => id === rule.id);
  if (!held || held.at > Date.now()) return but(`not for ${rule.for ?? HELD} seconds yet`);
  const { rules = [], pages } = screen;
  const isReady = (one: Rule) =>
    pages.some(({ id }) => id === one.page) && holding.some(({ id, at }) => id === one.id && at <= Date.now());
  const first = rules.findIndex(isReady);
  if (first >= 0 && first < rules.indexOf(rule)) return but(`rule ${first + 1} has priority`);
  return but("another page was opened there since");
}

/** Seconds a rule has to hold when it doesn't say. */
export const HELD = 3;

/** How a rule stands. Undefined: nobody has said yet. `nameOf`: what people call a value. `timeOf`: a time of day as the user has it. */
export function wordOf(
  rule: Rule,
  around: {
    stands?: WireRules;
    screen: Screen;
    is: string;
    nameOf: (value: string) => string;
    timeOf: (at: number) => string;
  },
): Word | undefined {
  const { stands, screen, is, nameOf, timeOf } = around;
  const one = (color: Color, words: string): Word => ({ color, words: [words] });
  if (!screen.pages.some(({ id }) => id === rule.page)) return one("warn", "Page missing. Select another page.");
  if (rule.off) return one("none", "Off");
  if (!stands) return undefined;
  const said = stands.rules.find((one) => one.rule.id === rule.id);
  if (!said || !same(said.rule, rule))
    return is === "saved" || is === "saving" ? undefined : one("warn", "Not on the displays yet");
  if (said.never === "page") return one("warn", "This condition requires display data. Choose another value.");
  if (said.never) return one("warn", "Unsupported condition. Check for updates.");
  const [lacking] = said.lacks ?? [];
  const not = lacking ? `Missing value “${nameOf(lacking)}”. Check Data sources.` : "Not true now";
  const on = stands.displays.filter(({ connections }) => connections > 0);
  if (on.length === 0) return said.holds ? one("ok", "True now, but no display shows this screen") : one("none", not);
  const all = on.map((display) => ({
    title: display.title,
    ...onDisplay(rule, said.holds, display, { screen, not, timeOf }),
  }));
  const isSame = all.every(({ words }) => words === all[0]?.words);
  return {
    color: all.some((each) => each.color === "ok") ? "ok" : "none",
    words: isSame ? [all[0]?.words ?? not] : all.map(({ title, words }) => `${title}: ${words}`),
    isShown: all.some((each) => each.isShown),
  };
}

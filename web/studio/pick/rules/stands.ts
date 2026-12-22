// How the rules of a screen stand, as the server says it. What decides a page is only there: here it is put into words, and nothing is
// worked out a second time.
import { useEffect, useMemo, useRef, useState } from "react";
import { namesIn } from "../../../engine/logic/condition.ts";
import type { Rule, Screen, WireRules, WireRulesDisplay } from "../../../formats/types.ts";
import type { State as Color } from "../../../ui/dot.tsx";
import { same } from "../../files/parts.ts";
import { theLive } from "../../live.ts";
import { ask, onServer } from "../../server.ts";

/** It is asked at least so often: somebody can touch a display. */
const EVERY = 2000;
/** And not more often than this, however fast a value changes. */
const APART = 400;
/** The server looks at a value that changed after so long. */
const LATER = 150;

const namesOf = (rules: readonly Rule[]): string[] => {
  const all = rules.flatMap(({ when }) => {
    try {
      return namesIn(when);
    } catch {
      // Of a newer version, in a form that can't be looked through.
      return [];
    }
  });
  return [...new Set(all.filter((name) => typeof name === "string"))];
};

/**
 * What the server says of the rules of this screen, for as long as somebody looks at some of them. Their values are listened to, so the
 * sources read them, and it is asked again when one changes. `is`: how the document stands, as what was just saved is news too.
 */
export function useStands(screen: string, rules: readonly Rule[], is: string): [WireRules | undefined, () => void] {
  const [stands, setStands] = useState<WireRules>();
  const now = useRef(() => {});
  const names = namesOf(rules).sort().join("\n");
  const isEmpty = rules.length === 0;
  useEffect(() => {
    if (isEmpty) return setStands(undefined);
    let isOver = false;
    let timer: ReturnType<typeof setTimeout> | undefined;
    let last = 0;
    let isAsking = false;
    let isOld = false;
    const plan = (inMs: number) => {
      clearTimeout(timer);
      timer = setTimeout(look, inMs);
    };
    const look = async () => {
      if (isOver || document.hidden) return;
      if (isAsking) {
        isOld = true;
        return;
      }
      isAsking = true;
      isOld = false;
      last = Date.now();
      const answer = await ask(`/api/rules?${new URLSearchParams({ screen })}`).catch(() => undefined);
      const said: WireRules | undefined = answer?.ok ? await answer.json().catch(() => undefined) : undefined;
      isAsking = false;
      if (isOver) return;
      setStands((before) => (same(before, said) ? before : said));
      const at = Date.now();
      const times = (said?.displays ?? []).flatMap((one) => [
        ...one.holding.map((held) => held.at),
        one.waits ?? 0,
        one.tried?.until ?? 0,
      ]);
      const next = Math.min(EVERY, ...times.filter((time) => time > at).map((time) => time - at + LATER));
      plan(isOld ? APART : next);
    };
    const soon = () => plan(Math.max(LATER, last + APART - Date.now()));
    now.current = soon;
    const stop = onServer(() => void look());
    document.addEventListener("visibilitychange", soon);
    const live = theLive();
    const ends = names ? names.split("\n").map((name) => live.listen(name, soon)) : [];
    return () => {
      isOver = true;
      clearTimeout(timer);
      stop();
      document.removeEventListener("visibilitychange", soon);
      for (const end of ends) end();
      now.current = () => {};
    };
  }, [screen, names, isEmpty]);
  useEffect(() => {
    if (is === "saved") now.current();
  }, [is]);
  return [stands, useMemo(() => () => now.current(), [])];
}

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

const clock = new Intl.DateTimeFormat(undefined, { hour: "2-digit", minute: "2-digit" });

/** Why its page is on this display, or why it isn't. The first thing that is in the way is said. */
function onDisplay(rule: Rule, holds: boolean, display: WireRulesDisplay, screen: Screen, not: string): One {
  const { waits, holding } = display;
  const isTouched = waits !== undefined && waits > Date.now();
  if (display.rule === rule.id) {
    const shown = (words: string): One => ({ color: "ok", words, isShown: true });
    if (display.tried) return shown("Decides now, under the page that is tried out");
    if (display.alert) return shown("Decides now, under the page an alert has opened");
    if (holds) return shown("Shown now");
    if (display.locked) return shown("Still shown, because the page is locked there");
    if (isTouched) return shown(`Still shown until ${clock.format(waits)}, because somebody touched it`);
    return shown("Shown now");
  }
  if (!holds) return { color: "none", words: not };
  const but = (words: string): One => ({ color: "ok", words: `True now, but ${words}` });
  if (display.fixed) return but("this display is set to show one page");
  if (display.off) return but("rules are switched off for this display");
  if (display.starts) return but("Sidegrid has just started and waits for its data sources");
  const held = holding.find(({ id }) => id === rule.id);
  if (!held || held.at > Date.now()) return but(`not for ${rule.for ?? HELD} seconds yet`);
  const { rules = [], pages } = screen;
  const isReady = (one: Rule) =>
    pages.some(({ id }) => id === one.page) && holding.some(({ id, at }) => id === one.id && at <= Date.now());
  const first = rules.findIndex(isReady);
  if (first >= 0 && first < rules.indexOf(rule)) return but(`rule ${first + 1} comes first`);
  if (display.locked) return but("the page is locked there");
  if (isTouched) return but(`somebody touched the display. Rules go on at ${clock.format(waits)}`);
  return but("another page was opened there since");
}

/** Seconds a rule has to hold when it doesn't say. */
export const HELD = 3;

/** How a rule stands. Undefined: nobody has said yet. `nameOf`: what people call a value. */
export function wordOf(
  rule: Rule,
  { stands, screen, is, nameOf }: { stands?: WireRules; screen: Screen; is: string; nameOf: (value: string) => string },
): Word | undefined {
  const one = (color: Color, words: string): Word => ({ color, words: [words] });
  if (!screen.pages.some(({ id }) => id === rule.page))
    return one("warn", "Its page isn't there any more, so it shows nothing");
  if (rule.off) return one("none", "Off");
  if (!stands) return undefined;
  const said = stands.rules.find((one) => one.rule.id === rule.id);
  if (!said || !same(said.rule, rule))
    return is === "saved" || is === "saving" ? undefined : one("warn", "Not on the displays yet");
  if (said.never === "page") return one("warn", "Never true: it asks for something that only a display knows");
  if (said.never) return one("warn", "Never true: Sidegrid can't read it. It can be of another version");
  const [lacking] = said.lacks ?? [];
  const not = lacking ? `Not true now: nobody says what “${nameOf(lacking)}” is` : "Not true now";
  const on = stands.displays.filter(({ connections }) => connections > 0);
  if (on.length === 0) return said.holds ? one("ok", "True now, but no display shows this screen") : one("none", not);
  const all = on.map((display) => ({ title: display.title, ...onDisplay(rule, said.holds, display, screen, not) }));
  const isSame = all.every(({ words }) => words === all[0]?.words);
  return {
    color: all.some((each) => each.color === "ok") ? "ok" : "none",
    words: isSame ? [all[0]?.words ?? not] : all.map(({ title, words }) => `${title}: ${words}`),
    isShown: all.some((each) => each.isShown),
  };
}

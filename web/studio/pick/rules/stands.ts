// How the rules of a screen stand, as the server says it. What decides a page is only there: nothing is worked out a second time.
import { useEffect, useMemo, useRef, useState } from "react";
import { namesIn } from "../../../engine/logic/condition.ts";
import type { Rule, WireRules } from "../../../formats/types.ts";
import { same } from "../../files/parts.ts";
import { theLive } from "../../live.ts";
import { ask, onServer } from "../../server.ts";

/** It is asked at least so often: somebody can touch a display. */
const EVERY = 2000;
/** And not more often than this, however fast a value changes. */
const APART = 400;
/** The server looks at a value that changed after so long. */
const LATER = 150;

const namesOf = (rules: readonly Pick<Rule, "when">[]): string[] => {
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
export function useStands(
  screen: string,
  rules: readonly Pick<Rule, "when">[],
  is: string,
): [WireRules | undefined, () => void] {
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
    /** The times that were still to come when it was asked last. */
    let coming: number[] = [];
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
      const at = Date.now();
      // What is said of a time changes when that is over, also when the server says the same as before.
      const isPast = coming.some((time) => time <= at);
      setStands((before) => (!isPast && same(before, said) ? before : said));
      const times = (said?.displays ?? []).flatMap((one) => [
        ...one.holding.map((held) => held.at),
        one.waits ?? 0,
        one.tried?.until ?? 0,
      ]);
      coming = times.filter((time) => time > at);
      const next = Math.min(EVERY, ...coming.map((time) => time - at + LATER));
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

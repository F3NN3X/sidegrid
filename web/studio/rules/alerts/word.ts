// How an alert stands, in words: what the server says of it, as people say it. Pure.
import type { Alert, WireAlertPast, WireAlertsNow } from "../../../formats/types.ts";
import type { State as Color } from "../../../ui/dot.tsx";

export type Stand = WireAlertsNow["alerts"][number];

export interface Word {
  color: Color;
  words: string;
}

export const SEVERITIES = [
  { value: "info", title: "Info", color: "ok" },
  { value: "warning", title: "Warning", color: "warn" },
  { value: "danger", title: "Danger", color: "bad" },
] as const satisfies readonly { value: Alert["severity"]; title: string; color: Color }[];
export const colorOf = (severity: string): Color => SEVERITIES.find(({ value }) => value === severity)?.color ?? "warn";

const QUIET = {
  hours: "These are quiet hours, so it only goes in the history",
  muted: "All are muted, so it only goes in the history",
};

const COUNTDOWN = "Never fires. Use an island rule for a countdown";

interface Around {
  stand: Stand | undefined;
  /** All alerts are switched off. */
  isAllOff: boolean;
  nameOf: (value: string) => string;
  timeOf: (at: number) => string;
  /** With its seconds, for what comes soon. */
  momentOf: (at: number) => string;
}

/** Undefined: nobody has said yet. */
export function wordOf(alert: Alert, { stand, isAllOff, nameOf, timeOf, momentOf }: Around): Word | undefined {
  const none = (words: string): Word => ({ color: "none", words });
  if (alert.off) return none("Off");
  if (isAllOff) return none("All alerts are off");
  if (!stand) return undefined;
  const { never, lacks = [], since, waits, on, seen, quiet, holds, last } = stand;
  if (never === "page") return { color: "warn", words: "Never comes: it asks for something that only a display knows" };
  if (never === "countdown") return { color: "warn", words: COUNTDOWN };
  if (never) return { color: "warn", words: "Never comes: Sidegrid can't read it. It can be of another version" };
  if (on) {
    const from = since === undefined ? "On now" : `On since ${timeOf(since)}`;
    if (seen) return none(`${from}, and somebody has seen it`);
    return { color: colorOf(alert.severity), words: quiet ? `${from}. ${QUIET[quiet]}` : from };
  }
  const also = [quiet && QUIET[quiet], last !== undefined && `Last: ${timeOf(last)}`].filter(Boolean);
  const all = (words: string) => [words, ...also].join(". ");
  if (waits !== undefined && waits > Date.now())
    return { color: "warn", words: all(`True now, and comes at ${momentOf(waits)} if it stays so`) };
  if (holds) return { color: "warn", words: all("True now") };
  if (alert.notice) return none(all("Waits for a notification"));
  const [lacking] = lacks;
  if (lacking) return none(all(`Can't come now: nobody says what “${nameOf(lacking)}” is`));
  return none(all("Not true now"));
}

const MINUTE = 60_000;

/** How often it would have come lately, in a sentence. */
export function pastOf(
  alert: Alert,
  { times, without = [], never, lacks = [], from, to, holds }: WireAlertPast,
  nameOf: (value: string) => string,
): string {
  if (never === "countdown") return `${COUNTDOWN}.`;
  if (never) return "It would never warn you: it asks for something Sidegrid can't know here.";
  if (alert.notice) return "How often it would have warned you can't be said: past notifications aren't kept.";
  if (without.length > 0) {
    const [one] = without;
    const what = without.length > 1 ? "Some of its values have" : `“${nameOf(one as string)}” has`;
    return `${what} no history, so nobody can say how often it would have warned you. It warns you all the same.`;
  }
  if (times === undefined) return "How often it would have warned you can't be said.";
  // Nothing was read of it at all in that time.
  if (to - from < 1000 && times.length === 0 && lacks.length > 0 && !holds)
    return "Nothing was read of it in the last five minutes.";
  const minutes = Math.round((to - from) / MINUTE);
  const span = minutes >= 5 ? "five minutes" : minutes > 1 ? `${minutes} minutes` : "minute";
  if (times.length === 0) return `It would not have warned you in the last ${span}.`;
  const often = times.length === 1 ? "once" : `${times.length} times`;
  return `It would have warned you ${often} in the last ${span}.`;
}

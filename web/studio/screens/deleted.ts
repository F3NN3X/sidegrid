// Deletes screens and takes them back. What was deleted is kept for as long as the window is open, wherever the user goes meanwhile.
import { useSyncExternalStore } from "react";
import type { Alerts, Displays, Settings } from "../../formats/types.ts";
import { type Around, isAway } from "../draw/around.ts";
import type { Doc } from "../files/document.ts";
import { ask } from "../server.ts";
import { again, type Shown, shownOf, without } from "./changes.ts";
import type { Own } from "./screen-card.tsx";
import { GONE, MINE, nextId, putBack, throwAway, versionOf, versionWhenBack } from "./server.ts";

/** A screen that was deleted, and what showed it. */
export interface Deleted {
  id: string;
  title: string;
  version: string;
  shown: Shown[];
  /** Displays without a screen of their own showed it. */
  wasUsual: boolean;
}

/** The files that name a screen for the displays. */
export interface Naming {
  displays: Doc<Displays>;
  settings: Doc<Settings>;
}

/** The newest first. */
let all: readonly Deleted[] = [];
const listeners = new Set<() => void>();

function put(now: readonly Deleted[]) {
  all = now;
  for (const call of listeners) call();
}

const listen = (call: () => void) => {
  listeners.add(call);
  return () => listeners.delete(call);
};

export const useDeleted = () => useSyncExternalStore(listen, () => all);
export const forget = (one: Deleted) => put(all.filter((other) => other !== one));

/** What has a name of its own for a screen, a widget and a theme: one can be called as the other. */
const OTHERS = ["widget", "theme", "use"];

const has = (value: unknown, name: string): boolean =>
  typeof value === "object" &&
  value !== null &&
  Object.entries(value).some(([key, one]) => (one === name ? !OTHERS.includes(key) : has(one, name)));

/** By their titles, the user's other screens and the alerts that name it. Undefined: the server doesn't answer. */
export async function namedBy(id: string, { screens }: Around) {
  const name = `${MINE}${id}`;
  const answer = await ask("/api/files/alerts").catch(() => undefined);
  if (isAway(answer)) return undefined;
  const { alerts = [] } = answer.ok ? ((await answer.json()) as Alerts) : {};
  const others = [...screens.values()].filter((one) => one.name.startsWith(MINE) && one.name !== name);
  return {
    screens: others.flatMap(({ doc }) => (doc && has(doc, name) ? [doc.title] : [])),
    alerts: alerts.filter((alert) => has(alert, name)).map(({ title }) => title),
  };
}

/** Has the displays show it again, where they weren't given something else since. */
function giveBack({ shown, wasUsual }: Deleted, id: string, { displays, settings }: Naming) {
  const screen = `${MINE}${id}`;
  if (shown.length > 0) displays.change(again(shown.map((one) => ({ ...one, screen }))));
  if (wasUsual) settings.change((now) => (now.screen ? undefined : { ...now, screen }));
}

/** Deletes it. Why not, or undefined when it is. `onWait`: no answer came, and whether it is deleted shows when the server is back. */
export async function deleteScreen(
  { id, title }: Own,
  naming: Naming,
  onWait: () => void,
): Promise<string | undefined> {
  const { displays, settings } = naming;
  const name = `${MINE}${id}`;
  const { version, why } = await versionOf(id);
  if (why) return `${title} isn't deleted. ${why}`;
  const doc = displays.state().doc;
  const one: Deleted = {
    id,
    title,
    version: version ?? "",
    shown: doc ? shownOf(doc, name) : [],
    wasUsual: settings.state().doc?.screen === name,
  };
  // First nobody is given it any more: the file of the displays can't name one that isn't there.
  if (one.shown.length > 0) displays.change(without(name));
  if (one.wasUsual) settings.change((now) => (now.screen === name ? { ...now, screen: undefined } : undefined));
  const isFree = (await Promise.all([displays.flush(), settings.flush()])).every(Boolean);
  if (!isFree) {
    giveBack(one, id, naming);
    return `${title} isn't deleted: what the displays show can't be saved now.`;
  }
  // Another window was first, and has it to take back.
  if (version === undefined) return undefined;
  const not = await throwAway(id, version);
  if (not) {
    if (not.code === GONE) onWait();
    // A display that is given one that is gone can't be changed any more, so this has to be known.
    if ((await versionWhenBack(id)) !== undefined) {
      giveBack(one, id, naming);
      return `${title} isn't deleted. ${not.say}`;
    }
  }
  put([one, ...all]);
  return undefined;
}

/** Takes it back, under another name when its own is taken by now. Why not, or undefined when it is there. */
export async function takeBack(one: Deleted, naming: Naming): Promise<string | undefined> {
  // It isn't offered twice.
  forget(one);
  const tried = new Set<string>();
  for (;;) {
    const id = nextId(one.id, tried);
    const not = await putBack(id, one.version);
    if (not?.code === "stale") {
      tried.add(id);
      continue;
    }
    if (not?.code === "missing") return `${one.title} can't be taken back any more.`;
    if (not && !(not.code === GONE && (await versionWhenBack(id)) === one.version)) {
      put([one, ...all]);
      return `${one.title} isn't back. ${not.say}`;
    }
    giveBack(one, id, naming);
    return undefined;
  }
}

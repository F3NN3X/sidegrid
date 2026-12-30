// Deletes screens and takes them back, with what the displays showed of them.
import type { Alerts, Displays, Screen, Settings } from "../../formats/types.ts";
import { type Around, isAway, withScreensNow } from "../draw/around.ts";
import { isEditor } from "../editor.ts";
import { ask } from "../server.ts";
import { type Deleted, remember, type Shown, takeBack } from "./deleted.ts";
import type { Change, Doc } from "./document.ts";
import { GONE, MINE, throwAway, versionOf, versionWhenBack } from "./whole.ts";

/** One of the user's screens. */
export interface Own {
  id: string;
  title: string;
  /** Left out: its file can't be read now. */
  doc?: Screen;
}

/** The files that name a screen for the displays. */
export interface Naming {
  displays: Doc<Displays>;
  settings: Doc<Settings>;
}

export const shownOf = ({ displays }: Displays, screen: string): Shown[] =>
  displays.filter((one) => one.screen === screen).map(({ id, page }) => ({ id, screen, page }));

/** Nobody is given a screen that isn't there. */
const without =
  (screen: string): Change<Displays> =>
  (doc) => ({
    ...doc,
    displays: doc.displays.map((one) => (one.screen === screen ? { ...one, screen: undefined, page: undefined } : one)),
  });

/** They show again what they showed. One that was given something else since keeps that. */
const again =
  (shown: Shown[]): Change<Displays> =>
  (doc) => ({
    ...doc,
    displays: doc.displays.map((one) => {
      const its = one.screen === undefined && shown.find(({ id }) => id === one.id);
      return its ? { ...one, ...its } : one;
    }),
  });

/** What has a name of its own for a screen, a widget and a theme: one can be called as the other. */
const OTHERS = ["widget", "theme", "use"];

const has = (value: unknown, name: string): boolean =>
  typeof value === "object" &&
  value !== null &&
  Object.entries(value).some(([key, one]) => (one === name ? !OTHERS.includes(key) : has(one, name)));

/** By their titles, the user's other screens and the alerts that name it. Undefined: the server doesn't answer. */
export async function namedBy(id: string, around: Around) {
  const name = `${MINE}${id}`;
  const [answer, now] = await Promise.all([ask("/api/files/alerts").catch(() => undefined), withScreensNow(around)]);
  if (isAway(answer) || !now) return undefined;
  const { alerts = [] } = answer.ok ? ((await answer.json()) as Alerts) : {};
  const others = [...now.screens.values()].filter((one) => one.name.startsWith(MINE) && one.name !== name);
  return {
    screens: others.flatMap(({ doc }) => (doc && has(doc, name) ? [doc.title] : [])),
    alerts: alerts.filter((alert) => has(alert, name)).map(({ title }) => title),
  };
}

/** Has the displays show it again, where they weren't given something else since. */
function giveBack({ shown = [], wasUsual }: Deleted, id: string, { displays, settings }: Naming) {
  const screen = `${MINE}${id}`;
  if (shown.length > 0) displays.change(again(shown.map((one) => ({ ...one, screen }))));
  if (wasUsual) settings.change((now) => (now.screen ? undefined : { ...now, screen }));
}

/** Deletes it. Why not, or undefined when it is. `onWait`: no answer came, and whether it is deleted shows when the server is back. */
export async function deleteScreen(
  { id, title, doc: screen }: Own,
  naming: Naming,
  onWait: () => void,
): Promise<string | undefined> {
  const { displays, settings } = naming;
  const name = `${MINE}${id}`;
  const { version, why, restored } = await versionOf("screens", id);
  if (why) return `Couldn't delete “${title}”. ${why}`;
  // Another PC doesn't change who shows it: while somebody does, the server says that it stays.
  const doc = isEditor ? undefined : displays.state().doc;
  const shown = doc ? shownOf(doc, name) : [];
  const one: Deleted = {
    kind: "screens",
    id,
    title,
    version: version ?? "",
    restored,
    shown,
    isTemplate: screen?.template === true,
    wasUsual: !isEditor && settings.state().doc?.screen === name,
  };
  // First nobody is given it any more: the file of the displays can't name one that isn't there.
  if (shown.length > 0) displays.change(without(name));
  if (one.wasUsual) settings.change((now) => (now.screen === name ? { ...now, screen: undefined } : undefined));
  const isFree = (await Promise.all([displays.flush(), settings.flush()])).every(Boolean);
  if (!isFree) {
    giveBack(one, id, naming);
    return `Couldn't delete “${title}” because the display settings can't be saved now.`;
  }
  // Another window was first, and has it to take back.
  if (version === undefined) return undefined;
  const { not, entry } = await throwAway("screens", id, version);
  if (not) {
    if (not.code === GONE) onWait();
    // A display that is given one that is gone can't be changed any more, so this has to be known.
    if ((await versionWhenBack("screens", id)) !== undefined) {
      giveBack(one, id, naming);
      return `Couldn't delete “${title}”. ${not.say}`;
    }
  }
  remember({ ...one, entry });
  return undefined;
}

/** Takes it back, under another name when its own is taken by now. Why not, or undefined when it is there. */
export async function takeScreenBack(one: Deleted, naming: Naming): Promise<string | undefined> {
  const back = await takeBack(one);
  if ("why" in back) return back.why;
  giveBack(one, back.id, naming);
  return undefined;
}

// What can be changed of the displays. Each finds its display by id, also when somebody else changed the others.
import type { Actions, Display, Displays, Gestures } from "../../formats/types.ts";
import type { Change } from "../files/document.ts";
import { GONE } from "../form/settings.ts";

const on =
  (id: string, change: (display: Display) => Display): Change<Displays> =>
  (doc) =>
    doc.displays.some((one) => one.id === id)
      ? { ...doc, displays: doc.displays.map((one) => (one.id === id ? change(one) : one)) }
      : undefined;

/** Sets some of its settings. One that is undefined isn't written, so it is as usual. */
export const set = (id: string, more: Partial<Display>) => on(id, (display) => ({ ...display, ...more }));

/** How many fingers, and what they do. */
export type Way = {
  [Fingers in keyof Gestures]-?: [Fingers, keyof NonNullable<Gestures[Fingers]> & string];
}[keyof Gestures];

/** What is done, by each way that does something, such as `two up`. */
export const waysOf = (gestures: Gestures = {}): Record<string, Actions> =>
  Object.fromEntries(
    Object.entries(gestures).flatMap(([fingers, ways]) =>
      Object.entries(ways as Record<string, Actions>).map(([way, actions]) => [`${fingers} ${way}`, actions]),
    ),
  );

/** Has several fingers do something else on it. What does nothing isn't written, and neither is what is empty by that. */
export const withWay =
  (
    id: string,
    [fingers, way]: Way,
    change: (now: Actions | undefined) => Actions | undefined | typeof GONE,
  ): Change<Displays> =>
  (doc) => {
    const { gestures = {} } = doc.displays.find((one) => one.id === id) ?? {};
    const ways: Record<string, Actions | undefined> = { ...gestures[fingers] };
    const next = change(ways[way]);
    if (next === GONE) return undefined;
    const { [way]: _, ...others } = ways;
    const own = next === undefined ? others : { ...ways, [way]: next };
    const { [fingers]: __, ...rest } = gestures;
    const all = Object.keys(own).length > 0 ? { ...gestures, [fingers]: own } : rest;
    return set(id, { gestures: Object.keys(all).length > 0 ? all : undefined })(doc);
  };

/** Has it show this screen. None: the one that is for all without their own. The page it was held to is one of the screen before. */
export const give = (id: string, screen: string | undefined) => set(id, { screen, page: undefined });

export const remove =
  (id: string): Change<Displays> =>
  (doc) => ({ ...doc, displays: doc.displays.filter((one) => one.id !== id) });

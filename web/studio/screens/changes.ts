// What can be changed of the displays. Each finds its display by id, also when somebody else changed the others.
import type { Display, Displays } from "../../formats/types.ts";
import type { Change } from "../files/document.ts";

const on =
  (id: string, change: (display: Display) => Display): Change<Displays> =>
  (doc) =>
    doc.displays.some((one) => one.id === id)
      ? { ...doc, displays: doc.displays.map((one) => (one.id === id ? change(one) : one)) }
      : undefined;

/** Sets some of its settings. One that is undefined isn't written, so it is as usual. */
export const set = (id: string, more: Partial<Display>) => on(id, (display) => ({ ...display, ...more }));

/** Has it show this screen. None: the one that is for all without their own. The page it was held to is one of the screen before. */
export const give = (id: string, screen: string | undefined) => set(id, { screen, page: undefined });

export const remove =
  (id: string): Change<Displays> =>
  (doc) => ({ ...doc, displays: doc.displays.filter((one) => one.id !== id) });

/** What a display showed of a screen that goes. */
export type Shown = Pick<Display, "id" | "screen" | "page">;

export const shownOf = ({ displays }: Displays, screen: string): Shown[] =>
  displays.filter((one) => one.screen === screen).map(({ id, page }) => ({ id, screen, page }));

/** Nobody is given a screen that isn't there. */
export const without =
  (screen: string): Change<Displays> =>
  (doc) => ({
    ...doc,
    displays: doc.displays.map((one) => (one.screen === screen ? { ...one, screen: undefined, page: undefined } : one)),
  });

/** They show again what they showed. One that was given something else since keeps that. */
export const again =
  (shown: Shown[]): Change<Displays> =>
  (doc) => ({
    ...doc,
    displays: doc.displays.map((one) => {
      const its = one.screen === undefined && shown.find(({ id }) => id === one.id);
      return its ? { ...one, ...its } : one;
    }),
  });

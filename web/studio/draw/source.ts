// What the studio gives the engine: the values of now, and what else is asked of the server for a screen. It asks as the app does, and
// nothing that is drawn in the studio ever sends a command.
import type { Source, Values, Went } from "../../engine/source.ts";
import type { Live } from "../../engine/values/live.ts";
import { frameOf } from "../../screen/frame.ts";
import { clock, drawnWith } from "../../screen/source.ts";
import { files } from "../files/use.ts";
import { theHearing, theLive } from "../live.ts";
import { ask } from "../server.ts";
import { isUntold, wonder } from "./around.ts";
import { withExamples } from "./examples.ts";

const NOTHING = async (): Promise<Went> => ({ isDone: false, why: "Nothing is sent from the studio." });

/** The addresses on the user's own network that web pages may be from, as the settings have them. */
const listed = () =>
  (files.open("settings").state().doc?.network?.pages ?? []).flatMap((page) => URL.parse(page)?.origin ?? []);

/** `screen` is the name of the one that is drawn, such as `mine/desk`: its files lie beside it. `hears`: a microphone too, when a card names it. */
export function sourceOf(screen: string, hears = false): Source {
  const with_ = drawnWith(ask, `/api/screens/${screen}/files`);
  return {
    values: withExamples(hears ? theHearing() : theLive(), isUntold),
    clock,
    ...with_,
    async file(name, stop) {
      // The server fetches one from the internet only when a saved screen names it.
      if (name.startsWith("https://")) await files.flush();
      return with_.file(name, stop);
    },
    wonder,
    // A stranger's page has no place in the window that has the key: its address is shown, or why no display shows it.
    frame(address) {
      const found = frameOf(address, listed(), location);
      return "why" in found ? found : undefined;
    },
    run: NOTHING,
    touch: NOTHING,
    answer: NOTHING,
    connection: () => undefined,
    onLost: () => () => {},
    seen: async () => false,
  };
}

/** The same for who tries a package that isn't installed: its themes are below `at`. */
export function triedSourceOf(screen: string, at: string, isTried: (theme: string) => boolean): Source {
  const base = sourceOf(screen);
  const below = drawnWith((path, options) => ask(path.replace(/^\/api(?=\/)/, at), options), at);
  return {
    ...base,
    isTried: true,
    theme: (asked) => (isTried(asked.use) ? below : base).theme(asked),
    themeFile: (asked, file) => (isTried(asked.use) ? below : base).themeFile(asked, file),
  };
}

/** The values of the moment in which each is first there. After that nobody listens to it any more. */
function ofNow(live: Live): Values {
  const held = new Map<string, unknown>();
  return {
    listen(name, listener) {
      if (held.has(name)) return () => {};
      let isOver = false;
      const end = () => {
        isOver = true;
        // It can be there at once, before anybody knows how to stop.
        queueMicrotask(() => stop());
      };
      const stop = live.listen(name, (_, value) => {
        if (isOver || value === undefined || value === null) return;
        held.set(name, value);
        end();
        listener();
      });
      return end;
    },
    get: (name) => (held.has(name) ? held.get(name) : live.get(name)),
    age: (name) => (held.has(name) ? 0 : live.age(name)),
    state: live.state,
  };
}

/** For a small picture: it stands still, and plays nothing. */
export function stillSourceOf(screen: string): Source {
  const at = Date.now();
  return {
    ...sourceOf(screen),
    values: ofNow(withExamples(theLive(), isUntold)),
    clock: { now: () => at, every: () => () => {} },
    stream: async () => undefined,
    video: async () => undefined,
  };
}

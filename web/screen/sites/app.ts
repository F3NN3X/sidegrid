// The way to the desktop app: only in a display's own window, and only with the key of that display.
import { appHere } from "../app.ts";
import { framesOf } from "../frames/app.ts";
import { ownKey } from "../server.ts";
import { Input } from "./input.ts";
import { Mice } from "./mouse.ts";
import { type Said, Sites } from "./sites.ts";

const app = appHere();

/** Undefined in a browser, in Rust Panel, and in a preview: sites keep nobody signed in there. */
export const sites =
  app &&
  new Sites(
    (sites) => app("site_place", { key: ownKey(), sites }) as Promise<Said[]>,
    (site) => app("site_again", { key: ownKey(), site }),
    () => new Input(framesOf(app), new Mice((site, mouse) => app("site_mouse", { key: ownKey(), site, mouse }))),
  );

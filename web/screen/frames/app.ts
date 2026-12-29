// The way through the desktop app: only in a display's own window, and only with the key of that display.
import { type Ask, appHere } from "../app.ts";
import { ownKey } from "../server.ts";
import { Frames } from "./frames.ts";

export const framesOf = (app: Ask) =>
  new Frames(async (touch) => (await app("touch_frame", { key: ownKey(), touch })) === true);

/** Undefined in a browser, and in Rust Panel. */
export function framesHere() {
  const app = appHere();
  return app && framesOf(app);
}

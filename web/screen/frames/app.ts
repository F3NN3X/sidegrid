// The way through the desktop app: only in a display's own window, and only with the key of that display.
import { ownKey } from "../server.ts";
import { Frames } from "./frames.ts";

/** What Tauri gives each page in a window of the app. */
interface Internals {
  invoke: (command: string, given: object) => Promise<unknown>;
}

const app = (window as { __TAURI_INTERNALS__?: Internals }).__TAURI_INTERNALS__;

/** Undefined in a browser, and in Rust Panel. */
export const framesHere = () =>
  app && new Frames(async (touch) => (await app.invoke("touch_frame", { key: ownKey(), touch })) === true);

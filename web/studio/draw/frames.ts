// What Edit says of a web page's address: why no display shows it, in the display's own words.
import type { Settings } from "../../formats/types.ts";
import { frameOf } from "../../screen/frame.ts";
import type { State } from "../files/document.ts";

/** The settings as far as this needs them. They are read, and heard of, only once a web page asks. */
export interface Read {
  state: () => Pick<State<Settings>, "doc" | "is">;
  listen: (call: () => void) => () => void;
}

/** A stranger's page has no place in the window that has the key, so it is never loaded: its address is shown, or why it isn't on a display. */
export const framesOf = (settings: () => Read, here: URL | Location) => ({
  frame(address: string): { why: string } | undefined {
    const { doc, is } = settings().state();
    // They can allow it, so until they are there nothing is said.
    if (!doc && is !== "missing") return undefined;
    const listed = (doc?.network?.pages ?? []).flatMap((page) => URL.parse(page)?.origin ?? []);
    const found = frameOf(address, listed, here);
    return "why" in found ? found : undefined;
  },
  onFrames: (call: () => void) => settings().listen(call),
});

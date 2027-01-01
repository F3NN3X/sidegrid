// The one live connection of this window. It is there from when somebody first needs it, and asks only for the names that are listened to.
import { connectLive, type Live } from "../engine/values/live.ts";
import { isMicrophone } from "../engine/values/microphone.ts";
import { moved } from "./moved.ts";
import { ask, onServer } from "./server.ts";

let live: Live | undefined;
let deaf: Live | undefined;

/** Everything but the sound of microphones: a list or a small picture never opens one. */
export function theLive(): Live {
  const all = theHearing();
  deaf ??= { ...all, listen: (name, listener) => (isMicrophone(name) ? () => {} : all.listen(name, listener)) };
  return deaf;
}

/** The same with them, for the card that is worked on. */
export function theHearing(): Live {
  if (live) return live;
  // The app gives this page its token when it is loaded: nothing is asked before that.
  const isThere = new Promise<void>((done) => onServer(done));
  live = connectLive({
    url: "/api/live",
    // No pages are turned here, and what a value is now is read as just that.
    keepUnwanted: 30_000,
    fetch: async (path, options) => {
      await isThere;
      return ask(String(path), options);
    },
  });
  live.on("moved", moved);
  return live;
}

/** Calls this when the server is there again after it was gone. What changed meanwhile, nobody told. */
export function onAgain(call: () => void): () => void {
  let isLost = false;
  return theLive().onStatus((status) => {
    if (status === "open" && isLost) call();
    isLost = status !== "open";
  });
}

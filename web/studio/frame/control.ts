// What acts on a display right now, for the status panel and search.
import type { WireControl } from "../../formats/types.ts";
import { NOT_THERE, send, whyNotDone } from "../server.ts";
import { look } from "./displays.ts";
import { say } from "./messages.tsx";

/** Why it wasn't done, in a sentence. */
export async function control(what: WireControl): Promise<string | undefined> {
  const why = await whyNotDone(send("POST", "/api/control", what));
  // Without a server nothing changed, and it says so at once.
  if (why !== NOT_THERE) await look();
  return why;
}

/** Has a display show its name on itself for a moment, or each its own. Only why not is said here: the rest is seen there. */
export async function showName(display?: string) {
  const why = await whyNotDone(send("POST", "/api/displays/name", { display }));
  if (why) say(why);
}

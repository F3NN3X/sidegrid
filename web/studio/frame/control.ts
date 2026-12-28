// What acts on a display right now, for the status panel and search.
import type { WireControl } from "../../formats/types.ts";
import { send, whyNot } from "../server.ts";
import { look } from "./displays.ts";
import { say } from "./messages.tsx";

/** Why it wasn't done, in a sentence. */
export async function control(what: WireControl): Promise<string | undefined> {
  try {
    const answer = await send("POST", "/api/control", what);
    const why = answer.ok ? undefined : await whyNot(answer);
    await look();
    return why;
  } catch {
    return "Server not responding. Check that Sidegrid is running.";
  }
}

/** Has a display show its name on itself for a moment, or each its own. Only why not is said here: the rest is seen there. */
export async function showName(display?: string) {
  try {
    const answer = await send("POST", "/api/displays/name", { display });
    if (!answer.ok) say(await whyNot(answer));
  } catch {
    say("Server not responding. Check that Sidegrid is running.");
  }
}

// What acts on a display right now, for the status panel and search.
import type { WireControl } from "../../formats/types.ts";
import { send, whyNot } from "../server.ts";
import { look } from "./displays.ts";

/** Why it wasn't done, in a sentence. */
export async function control(what: WireControl): Promise<string | undefined> {
  try {
    const answer = await send("POST", "/api/control", what);
    const why = answer.ok ? undefined : await whyNot(answer);
    await look();
    return why;
  } catch {
    return "The server doesn't answer.";
  }
}

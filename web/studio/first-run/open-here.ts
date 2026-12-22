// A display on this PC in one press: it is let in here, and its page opens in the browser with its key. Nobody has to type a code.
import type { WireLetIn, WirePair, WirePaired } from "../../formats/types.ts";
import { PAGE } from "../pick/display/let-in.tsx";
import { ask, send, whyNot } from "../server.ts";

interface Asked {
  title: string;
  /** The display that it is. It gets another key, so its page before this one is over. Left out: a new one. */
  display?: string;
  /** What a new one shows. */
  screen?: string;
}

/** Its id, or why there is none. It can be there without its page: opened again, it is the same one. */
export async function openHere(asked: Asked, onLetIn: (id: string) => void): Promise<string | undefined> {
  try {
    const waits = await ask("/api/pair", { method: "POST" });
    if (!waits.ok) return whyNot(waits);
    const { code, secret } = (await waits.json()) as WirePair;
    const letIn = await send("POST", "/api/displays/pair", { code, ...asked });
    if (!letIn.ok) return whyNot(letIn);
    onLetIn(((await letIn.json()) as WireLetIn).id);
    const paired = await fetch("/api/pair", { headers: { Authorization: `Bearer ${secret}` } });
    if (paired.status !== 200) return "Its page can't be opened now. Try it again.";
    const { key } = (await paired.json()) as WirePaired;
    // In the app that is the user's own browser.
    window.open(`${PAGE}#${key}`, "_blank", "noopener");
    return undefined;
  } catch {
    return "The server doesn't answer. Try it again.";
  }
}

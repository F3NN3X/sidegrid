// A key of a Stream Deck that stays down as long as a finger is on it. The server lets it go by itself when the page's live connection
// ends, or when it hears nothing of the finger for some seconds. No React.
import type { WireDo } from "../../formats/types";

/** How often it is said that the finger is still there. The server waits three times as long. */
const EVERY = 2000;

/** Sends one command. False: it wasn't done. `last`: the page may be closing. */
export type SendCommand = (command: WireDo, last?: boolean) => Promise<boolean>;

/**
 * Puts a finger on a key, and gives back how to take it off. Each word waits for the one before it, so an up never comes before its down.
 * `connection` is the page's live connection. Without one nobody would notice that the page is gone, so it is a short press then.
 */
export function pressKey(send: SendCommand, connection: string | undefined, deck: string, key: string): () => void {
  const command: WireDo = { do: "deck.press", with: { deck, key } };
  if (!connection) {
    void send(command).catch(() => false);
    return () => {};
  }
  const say = (finger: "down" | "still" | "up") =>
    send({ ...command, finger, connection }, finger === "up").catch(() => false);
  let last = say("down");
  let isWaiting = false;
  const timer = setInterval(async () => {
    // One that takes long isn't said twice.
    if (isWaiting) return;
    isWaiting = true;
    const before = last;
    last = before.then(() => say("still"));
    const [was, is] = [await before, await last];
    // One can be lost on the way. After two in a row nobody listens.
    if (!was && !is) clearInterval(timer);
    isWaiting = false;
  }, EVERY);
  let isUp = false;
  return () => {
    if (isUp) return;
    isUp = true;
    clearInterval(timer);
    // Also after something that failed: it can have been heard all the same.
    last = last.then(() => say("up"));
  };
}

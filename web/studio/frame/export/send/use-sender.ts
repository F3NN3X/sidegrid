// The user's sign-in to send packages to Themely, as the server tells it. It is another one than that for what they bought, and the server has
// it only until Sidegrid closes.
import { useCallback, useEffect, useState } from "react";
import type { WireSend } from "../../../../formats/types.ts";
import { ask, NOT_THERE } from "../../../server.ts";
import { whyNot } from "../../open/offer.ts";

/** While the user is at a sign-in the server is asked this often. That asks nothing of Themely. */
const WAITS = 2000;

export interface Sender {
  /** Undefined until it is known. */
  now?: WireSend;
  /** Why the server didn't do what was pressed last. */
  said?: string;
  isBusy: boolean;
  /** Whether something can be sent now. */
  isReady: boolean;
  signIn: () => Promise<void>;
  /** Asks Themely who it is. */
  look: () => Promise<void>;
  signOut: () => Promise<void>;
}

export function useSender(): Sender {
  const [now, setNow] = useState<WireSend>();
  const [said, setSaid] = useState<string>();
  const [isBusy, setBusy] = useState(false);

  const get = useCallback(async (path = "", method = "GET") => {
    try {
      const answer = await ask(`/api/send${path}`, { method });
      if (!answer.ok) return (await whyNot(answer)).say;
      setNow((await answer.json()) as WireSend);
      return undefined;
    } catch {
      return NOT_THERE;
    }
  }, []);
  const press = async (path: string, method?: string) => {
    setBusy(true);
    setSaid(undefined);
    setSaid(await get(path, method));
    setBusy(false);
  };
  useEffect(() => void get(), [get]);

  const isReady = now?.state === "in" && now.publisher !== undefined;
  /** The code isn't typed in yet, or it was and Themely is asked who that is. */
  const isWaiting = now?.signIn !== undefined || (now?.state === "in" && !isReady && !now.missing && !now.say);
  useEffect(() => {
    if (!isWaiting || isBusy) return;
    // biome-ignore lint/style/noRestrictedGlobals: only until the sign-in on another page is done, while this one is covered.
    const timer = setInterval(() => void get(), WAITS);
    return () => clearInterval(timer);
  }, [isWaiting, isBusy, get]);

  return {
    now,
    said,
    isBusy,
    isReady,
    signIn: () => press("/sign-in", "POST"),
    look: () => press("?now=true"),
    signOut: () => press("", "DELETE"),
  };
}

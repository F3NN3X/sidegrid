// The package that is tried now: got when it is asked for, and let go of when the user leaves.
import { useEffect, useState } from "react";
import type { WireMarketTry } from "../../../formats/types.ts";
import { whyNot } from "../../frame/open/offer.ts";
import { ask, onServer } from "../../server.ts";

/** Milliseconds after which it is asked whether it is still there: it ends after a day, and when Themely takes it back. */
const EVERY = 60_000;

export type Trying =
  | { is: "coming" }
  | { is: "here"; tried: WireMarketTry }
  /** It couldn't be got: why. */
  | { is: "not"; say: string }
  /** It was here, and the server has it no more. */
  | { is: "over" };

const COMING: Trying = { is: "coming" };

/** The last one is let go of before the next is asked for, or it would end that one. */
let ending: Promise<unknown> = Promise.resolve();

async function got(id: string, signal: AbortSignal): Promise<Trying> {
  try {
    const answer = await ask(`/api/market/${encodeURIComponent(id)}/try`, { method: "POST", signal });
    if (answer.ok) return { is: "here", tried: (await answer.json()) as WireMarketTry };
    return { is: "not", say: (await whyNot(answer)).say };
  } catch {
    return { is: "not", say: "Server not responding. Check that Sidegrid is running." };
  }
}

/** `again` gets it once more. */
export function useTried(id: string): { now: Trying; again: () => void } {
  const [now, setNow] = useState<Trying>(COMING);
  const [turn, setTurn] = useState(0);
  // biome-ignore lint/correctness/useExhaustiveDependencies: each turn is another try.
  useEffect(() => {
    const stop = new AbortController();
    let isAsked = false;
    let key: string | undefined;
    setNow(COMING);
    const look = async () => {
      if (key === undefined) return;
      const answer = await ask(`/api/market-try/${key}`, { signal: stop.signal }).catch(() => undefined);
      if (answer?.status !== 404 || stop.signal.aborted) return;
      key = undefined;
      setNow({ is: "over" });
    };
    const begin = async () => {
      await ending;
      if (stop.signal.aborted) return;
      const next = await got(id, stop.signal);
      if (stop.signal.aborted) return;
      key = next.is === "here" ? next.tried.key : undefined;
      setNow(next);
    };
    // Called again when the server is another one, and that one has nothing of it.
    const leave = onServer(() => {
      if (isAsked) return void look();
      isAsked = true;
      void begin();
    });
    const timer = setInterval(look, EVERY);
    const end = () => {
      stop.abort();
      if (!isAsked) return;
      const path = `/api/market/${encodeURIComponent(id)}/try`;
      ending = ask(path, { method: "DELETE", keepalive: true }).catch(() => {});
    };
    window.addEventListener("pagehide", end);
    return () => {
      leave();
      clearInterval(timer);
      window.removeEventListener("pagehide", end);
      end();
    };
  }, [id, turn]);
  return { now, again: () => setTurn((count) => count + 1) };
}

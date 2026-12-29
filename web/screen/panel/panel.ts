// The fingers of a display whose touchscreen Sidegrid reads over USB: from the server, through the glass, to the page.
import { useEffect, useLayoutEffect, useState, useSyncExternalStore } from "react";
import type { WireError, WirePanel } from "../../formats/types.ts";
import { framesHere } from "../frames/app.ts";
import { ask } from "../server.ts";
import { takeStream } from "../source.ts";
import { Glass, type Reading } from "./glass.ts";

/** Milliseconds until it is asked again after the answer ended. */
const AGAIN = 1000;

/** Milliseconds that is said for that web pages get no touch, after a finger on one. */
const SAYS = 10_000;

/** Everything of an answer that goes on, as it comes. */
async function each({ body }: Response, hear: (said: WirePanel) => void) {
  const reader = body?.pipeThrough(new TextDecoderStream()).getReader();
  let rest = "";
  try {
    for (;;) {
      const { done, value } = (await reader?.read()) ?? { done: true };
      if (done) return;
      const parts = (rest + value).split("\n\n");
      rest = parts.pop() ?? "";
      for (const part of parts) if (part.startsWith("data: ")) hear(JSON.parse(part.slice(6)));
    }
  } finally {
    // Also when something in it can't be read: an answer that is left open would go on having the fingers.
    reader?.cancel().catch(() => {});
  }
}

/** Reads until it is stopped, or until the server says that there is nothing to read here. */
async function follow(hear: (said: WirePanel) => void, stop: AbortSignal) {
  while (!stop.aborted) {
    try {
      const answer = await ask("/api/panel", { signal: stop });
      if (answer.ok) await each(answer, hear);
      else if (answer.status < 500) {
        const { say } = ((await answer.json()) as WireError).error;
        return stop.aborted ? undefined : hear({ state: "wrong", why: say });
      }
    } catch {
      // The connection is gone, or what came can't be read. It is asked again.
    }
    // Whatever ended it, a finger that was there presses nothing any more.
    if (stop.aborted) return;
    hear({ state: "missing" });
    await new Promise((done) => setTimeout(done, AGAIN));
  }
}

const isSeen = () => !document.hidden;
function hearSeen(turned: () => void) {
  document.addEventListener("visibilitychange", turned);
  return () => document.removeEventListener("visibilitychange", turned);
}

/**
 * Hands on the fingers as long as the display has such a touchscreen, the server is there and the page can be seen. Gives how it is, for
 * whoever looks for a fault. `isRefused`: the engine lets no finger onto web pages, and one was there just now.
 */
export function usePanel(isOn: boolean, reading: Reading): { panel?: WirePanel; isRefused: boolean } {
  const [frames] = useState(framesHere);
  const [glass] = useState(() => new Glass(frames));
  const [said, setSaid] = useState<WirePanel>();
  const [isRefused, setRefused] = useState(false);
  useEffect(() => {
    if (!frames) return;
    let timer: ReturnType<typeof setTimeout> | undefined;
    frames.refused = () => {
      setRefused(true);
      clearTimeout(timer);
      timer = setTimeout(setRefused, SAYS, false);
    };
    return () => {
      clearTimeout(timer);
      frames.refused = undefined;
    };
  }, [frames]);
  // Another page of this display can be the one that is seen, and only one has the fingers.
  const isHere = useSyncExternalStore(hearSeen, isSeen) && isOn;
  useLayoutEffect(() => {
    glass.reading = reading;
  });
  useLayoutEffect(() => {
    if (!isHere) return;
    const stop = new AbortController();
    // Before anything on the page asks for a clip: this is one connection less for those.
    const give = takeStream();
    const hear = (said: WirePanel) => {
      if (stop.signal.aborted) return;
      glass.hear(said);
      if (said.state) setSaid(said);
    };
    void follow(hear, stop.signal);
    return () => {
      stop.abort();
      give();
      glass.letGo();
      setSaid(undefined);
    };
  }, [isHere, glass]);
  return { panel: said, isRefused };
}

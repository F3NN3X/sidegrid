// Loads the page again each night, so nothing it holds grows for weeks and what web pages keep of a visitor goes. Never while the server
// is gone: the last picture would be lost with it.
import { useEffect, useRef } from "react";
import { ask } from "./server.ts";

/** Between these hours, when nobody has touched it for so long, in ms, and how often it is looked at. */
const [FROM, UNTIL] = [4, 6];
const [RESTS, LOOK] = [600_000, 60_000];

interface Night {
  /** When the page was loaded, and when somebody touched it last, in ms since 1970. */
  loaded: number;
  touched: () => number;
  /** Whether the server gives the page and what is on it. */
  isThere: () => Promise<boolean>;
  reload: () => void;
}

/** Once a night: a page that was loaded in this one has had its turn. */
function isDue(now: Date, { loaded, touched }: Night): boolean {
  const begun = new Date(now).setHours(FROM, 0, 0, 0);
  const isNight = now.getHours() >= FROM && now.getHours() < UNTIL;
  return isNight && loaded < begun && now.getTime() - touched() >= RESTS;
}

/** Looks now and then whether it is time. Returns how to stop. */
export function nightly(night: Night): () => void {
  let isOver = false;
  const look = async () => {
    if (!isDue(new Date(), night)) return;
    const isThere = await night.isThere().catch(() => false);
    // Somebody can have come while it was asked.
    if (isThere && !isOver && isDue(new Date(), night)) night.reload();
  };
  const timer = setInterval(() => void look(), LOOK);
  return () => {
    isOver = true;
    clearInterval(timer);
  };
}

const PATIENCE = 10_000;
async function isThere() {
  const signal = AbortSignal.timeout(PATIENCE);
  const page = fetch(location.pathname, { cache: "no-store", signal });
  const all = await Promise.all([page, ask("/api/screen", { signal })]);
  return all.every(({ ok }) => ok);
}

/** Loads the page again at once, as long as the server is there to give it. */
export async function loadAgain() {
  if (await isThere().catch(() => false)) location.reload();
}

export function useNightly(isOn: boolean) {
  const touched = useRef(0);
  useEffect(() => {
    const stop = new AbortController();
    const heard = () => {
      touched.current = Date.now();
    };
    for (const name of ["pointerdown", "keydown"])
      addEventListener(name, heard, { capture: true, passive: true, signal: stop.signal });
    return () => stop.abort();
  }, []);
  useEffect(() => {
    if (!isOn) return;
    const reload = () => location.reload();
    return nightly({ loaded: performance.timeOrigin, touched: () => touched.current, isThere, reload });
  }, [isOn]);
}

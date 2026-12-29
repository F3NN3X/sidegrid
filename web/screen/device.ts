// What a page can ask of the device it is on: to stay awake, and to fill its screen. Not every browser can, and then the display says so
// for a while.
import { useEffect, useState } from "react";
import type { Display } from "../formats/types.ts";
import { keepAwake, wayOf } from "./awake.ts";

/** Milliseconds that is said. */
const SAYS = 15_000;
const NOT_AWAKE = {
  http: "Can't keep this device awake: this browser allows it only at an https address. Turn off its screen timeout instead.",
  browser: "Can't keep this device awake in this browser. Turn off its screen timeout instead.",
};
const NOT_FULL = "This browser has no full screen.";

/** The first tap has it fill the screen: a browser does so only for a finger. Who leaves that has it as it was until it is loaded again. */
function fillOnTap(): () => void {
  const stop = new AbortController();
  const tapped = () => {
    if (document.fullscreenElement) return stop.abort();
    // The next tap tries it again when this one was none for the browser.
    document.documentElement.requestFullscreen({ navigationUI: "hide" }).then(
      () => stop.abort(),
      (error) => console.warn("The page doesn't fill the screen:", error),
    );
  };
  addEventListener("click", tapped, { capture: true, signal: stop.signal });
  return () => stop.abort();
}

/** Gives what of it this browser doesn't do, in sentences, for as long as they are to be read. */
export function useDevice({ awake = false, full = false }: Partial<Display>): string[] {
  const [notAwake, setNotAwake] = useSaid();
  const [notFull, setNotFull] = useSaid();
  useEffect(() => {
    if (!awake) return;
    const way = wayOf();
    if (way) return keepAwake(way, () => setNotAwake(NOT_AWAKE.browser));
    setNotAwake(isSecureContext ? NOT_AWAKE.browser : NOT_AWAKE.http);
  }, [awake, setNotAwake]);
  useEffect(() => {
    if (!full) return;
    if (document.fullscreenEnabled) return fillOnTap();
    setNotFull(NOT_FULL);
  }, [full, setNotFull]);
  return [notAwake, notFull].filter((say) => say !== undefined);
}

/** A sentence that goes by itself. */
function useSaid() {
  const [say, setSay] = useState<string>();
  useEffect(() => {
    if (say === undefined) return;
    const timer = setTimeout(() => setSay(undefined), SAYS);
    return () => clearTimeout(timer);
  }, [say]);
  return [say, setSay] as const;
}

// The way back from a card that fills the display: a button for a finger, Escape, and by itself after a while.
import { useEffect, useMemo, useRef } from "react";
import { DONE } from "../actions/run";
import { both, touches } from "../actions/use";
import { Icon } from "../icons/icon";
import { type Reads, useOwnScope } from "./scope";

const MINUTE = 60_000;
/** How long a finger that is still there is waited for. */
const AGAIN = 1000;

/** `top` and `right` keep it out from under the island, in px. */
export function Shrink({ minutes, top, right, ...reads }: Reads & { minutes: number; top: number; right: number }) {
  const { wide, fingers, opened } = reads.shared;
  const scope = useOwnScope("wide", reads);
  const button = useRef<HTMLButtonElement>(null);
  const touched = useMemo(() => {
    const tap = () => ({
      run: async () => {
        wide.close();
        return DONE;
      },
    });
    return both<HTMLButtonElement>(touches(fingers, { tap }));
  }, [wide, fingers]);
  useEffect(() => {
    // Whoever came with the keyboard goes on here, and back to where they were.
    const root = (button.current as HTMLButtonElement).getRootNode() as ShadowRoot;
    const before = root.activeElement as HTMLElement | null;
    button.current?.focus({ preventScroll: true });
    // On the window: a touch on the card takes the focus from here.
    const typed = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      event.preventDefault();
      event.stopPropagation();
      // What was opened over it goes first.
      if (opened.isOpen) opened.close();
      else wide.close();
    };
    window.addEventListener("keydown", typed, true);
    return () => {
      window.removeEventListener("keydown", typed, true);
      if (before?.isConnected) before.focus({ preventScroll: true });
    };
  }, [wide, opened]);
  useEffect(() => {
    if (minutes <= 0) return;
    let timer: ReturnType<typeof setTimeout>;
    const end = () => {
      if (fingers.isDown) timer = setTimeout(end, AGAIN);
      else wide.close();
    };
    const wait = () => {
      clearTimeout(timer);
      timer = setTimeout(end, minutes * MINUTE);
    };
    wait();
    const deaf = fingers.hear(wait);
    return () => {
      deaf();
      clearTimeout(timer);
    };
  }, [minutes, wide, fingers]);
  return (
    <button
      type="button"
      className="sizes shrink"
      aria-label="Exit full screen"
      style={{ top, right }}
      ref={(node) => {
        button.current = node;
        return touched(node);
      }}
    >
      <Icon name="close" scope={scope} />
    </button>
  );
}

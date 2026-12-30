// Whether somebody can see something: a web page and a video run only then.
import { createContext, type RefObject, useContext, useEffect, useState } from "react";
import { isResting } from "./rest.ts";

const isHiddenNow = () => document.hidden && !isResting();

/** The display is dark. */
export const Dark = createContext(false);
/** Something else is in the place of the card's own view. */
export const Covered = createContext(false);
/** Another card fills the display, over this one. */
export const Behind = createContext(false);

/**
 * Not while the display is dark, its card is covered, its page is in the background, or the node has no room on its card.
 * A page that only rests keeps what it has: taken out, it would leave a hole in the last picture, and be loaded anew each time.
 */
export function useSeen(ref: RefObject<Element | null>): boolean {
  const [isDark, isCovered] = [useContext(Dark), useContext(Covered)];
  const [isThere, setThere] = useState(false);
  const [isHidden, setHidden] = useState(isHiddenNow);
  useEffect(() => {
    if (!ref.current) return;
    const observer = new IntersectionObserver((all) => setThere(all.at(-1)?.isIntersecting === true));
    observer.observe(ref.current);
    const turned = () => setHidden(isHiddenNow());
    document.addEventListener("visibilitychange", turned);
    return () => {
      observer.disconnect();
      document.removeEventListener("visibilitychange", turned);
    };
  }, [ref]);
  return isThere && !isDark && !isCovered && !isHidden;
}

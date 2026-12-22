// Whether somebody can see something: a web page and a video run only then.
import { createContext, type RefObject, useContext, useEffect, useState } from "react";

/** The display is dark. */
export const Dark = createContext(false);
/** Something else is in the place of the card's own view. */
export const Covered = createContext(false);

/** Not while the display is dark, its card is covered, its page is in the background, or the node has no room on its card. */
export function useSeen(ref: RefObject<Element | null>): boolean {
  const [isDark, isCovered] = [useContext(Dark), useContext(Covered)];
  const [isThere, setThere] = useState(false);
  const [isHidden, setHidden] = useState(() => document.hidden);
  useEffect(() => {
    if (!ref.current) return;
    const observer = new IntersectionObserver((all) => setThere(all.at(-1)?.isIntersecting === true));
    observer.observe(ref.current);
    const turned = () => setHidden(document.hidden);
    document.addEventListener("visibilitychange", turned);
    return () => {
      observer.disconnect();
      document.removeEventListener("visibilitychange", turned);
    };
  }, [ref]);
  return isThere && !isDark && !isCovered && !isHidden;
}

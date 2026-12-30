// A page that an alert dims, blurs or lies on: a finger does nothing there (see Behind), and neither does a keyboard or a screen reader.
import { type RefObject, useLayoutEffect } from "react";
import type { Fingers } from "../../actions/fingers";

/** What stays: the alert itself, and the words of what was pressed. */
const STAYS = ".over, .words-of, .behind, .alert";

/** Shuts what is there, and what comes meanwhile, such as another page. Gives what opens it, and puts the keyboard back where it was. */
function shut(over: HTMLElement, isFull: boolean): () => void {
  const stage = over.parentElement as HTMLElement;
  const root = stage.getRootNode() as ShadowRoot | Document;
  const had = root.activeElement;
  const all = new Set<Element>();
  const put = () => {
    // What left, such as a page that was turned, isn't kept for as long as the alert is there.
    for (const one of all) {
      if (one.parentElement === stage || one.parentElement === over) continue;
      one.removeAttribute("inert");
      all.delete(one);
    }
    for (const one of [...stage.children, ...over.children]) {
      const isLeft = one.matches(STAYS) || (!isFull && one.matches(".island")) || one.hasAttribute("inert");
      if (isLeft) continue;
      one.setAttribute("inert", "");
      all.add(one);
    }
  };
  put();
  const observer = new MutationObserver(put);
  for (const node of [stage, over]) observer.observe(node, { childList: true });
  return () => {
    observer.disconnect();
    for (const one of all) one.removeAttribute("inert");
    if (had instanceof HTMLElement && had.isConnected && !root.activeElement) had.focus({ preventScroll: true });
  };
}

/** `isShut`: an alert is there that covers the page. What a finger was doing on that is given up. */
export function useShut(alert: RefObject<HTMLElement | null>, isShut: boolean, isFull: boolean, fingers: Fingers) {
  useLayoutEffect(() => {
    const over = alert.current?.parentElement;
    if (!isShut || !over) return undefined;
    fingers.drop();
    return shut(over, isFull);
  }, [alert, isShut, isFull, fingers]);
}

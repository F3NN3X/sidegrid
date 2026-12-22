import { useEffect } from "react";

/**
 * Keeps the focus in the window. What has it can go away or be off for a moment, and the browser then gives it to nobody: the next Tab
 * would begin at the top. It comes back to what had it, or else goes to the card or the middle that it was in.
 */
export function useFocusKept() {
  useEffect(() => {
    let last: Element | undefined;
    let around: Element[] = [];
    const isOff = () => !last?.isConnected || last.matches(":disabled");
    const got = (event: FocusEvent) => {
      last = event.target as Element;
      around = [];
      for (let at = last.parentElement; at; at = at.parentElement) if (at.matches("main, aside")) around.push(at);
    };
    // Whoever presses beside everything wants it nowhere. What goes away says the same, so it is looked at when it is gone.
    const lost = () =>
      queueMicrotask(() => {
        if (document.activeElement === document.body && !isOff()) last = undefined;
      });
    const watcher = new MutationObserver(() => {
      if (!last || document.activeElement !== document.body) return;
      if (last.isConnected) return last.matches(":disabled") ? undefined : (last as HTMLElement).focus();
      const to = around.find((e) => e.isConnected) ?? document.querySelector("main");
      (to as HTMLElement | null)?.focus();
    });
    document.addEventListener("focusin", got);
    document.addEventListener("focusout", lost);
    // Values that change are text, and that isn't watched.
    watcher.observe(document.body, { childList: true, subtree: true, attributeFilter: ["disabled"] });
    return () => {
      document.removeEventListener("focusin", got);
      document.removeEventListener("focusout", lost);
      watcher.disconnect();
    };
  }, []);
}

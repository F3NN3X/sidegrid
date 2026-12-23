import { useEffect } from "react";
import { isKey } from "./keys/list.ts";

const TABS = "a[href], button, input, select, textarea, summary, [tabindex]";

/** What Tab stops at in here, one after the other. */
export const stopsIn = (part: Element): HTMLElement[] =>
  [...part.querySelectorAll<HTMLElement>(TABS)].filter(
    (one) =>
      one.tabIndex >= 0 && !one.matches(":disabled") && !one.closest("[inert]") && one.checkVisibility(LOOKED_AT),
  );
const LOOKED_AT = { visibilityProperty: true };

/** What has it is a part of the window: a bar, a list, the middle, the details. */
const PART = "[data-part-of-window], main, aside";

/** Gives the focus to a part: to itself, or to what is on in it, or to the first there is. Whether it could. */
function enter(part: HTMLElement): boolean {
  if (part.hasAttribute("tabindex")) part.focus();
  else {
    const stops = stopsIn(part);
    (stops.find((one) => one.matches("[aria-current]")) ?? stops[0])?.focus();
  }
  return part.contains(document.activeElement);
}

/** F6 goes from one part of the window to the next, as in Windows' own programs, and with Shift back. */
export function useParts() {
  useEffect(() => {
    const hear = (event: KeyboardEvent) => {
      if (!isKey(event, "part")) return;
      event.preventDefault();
      if (document.querySelector('dialog[open], [popover="auto"]:popover-open')) return;
      const parts = [...document.querySelectorAll<HTMLElement>(PART)].filter((part) => part.checkVisibility());
      const at = parts.findLastIndex((part) => part.contains(document.activeElement));
      const by = event.shiftKey ? -1 : 1;
      const from = at < 0 && by < 0 ? parts.length : at;
      for (let n = 1; n <= parts.length; n += 1) {
        const next = parts[(from + n * by + parts.length * 2) % parts.length];
        // One that has nothing to press is gone past.
        if (next && enter(next)) return;
      }
    };
    window.addEventListener("keydown", hear);
    return () => window.removeEventListener("keydown", hear);
  }, []);
}

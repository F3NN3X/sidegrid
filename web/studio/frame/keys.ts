import { useEffect, useRef } from "react";

const FIELDS = "input, textarea, select";
/** What is typed in one of these has an undo of its own. */
export const TEXTS = 'textarea, input:not([type="checkbox"], [type="radio"], [type="range"], [type="color"])';

/** Its list is open, and Escape closes that. Not every browser can say so. */
const OPEN = CSS.supports("selector(:open)") ? "select:open" : undefined;

/** Whether the keys are for something else: one of these fields, Help, or what lies over the section. */
export function isTaken({ key, target, defaultPrevented }: KeyboardEvent, fields = FIELDS): boolean {
  if (defaultPrevented) return true;
  const at = target as Element;
  const isEscape = key === "Escape";
  if (isEscape && OPEN && at.matches?.(OPEN)) return true;
  // A list, a switch or a radio has no use for Escape, so it steps back from there too.
  const own = isEscape && fields === FIELDS ? TEXTS : fields;
  if (at.closest?.(`${own}, dialog, [popover], [data-help-panel]`)) return true;
  return document.querySelector('dialog[open], [popover="auto"]:popover-open') !== null;
}

/** Hears every key that nobody else takes, while this section is open. `fields`: those that take them. Left out: all of them. */
export function useKeys(typed: (event: KeyboardEvent) => void, fields?: string) {
  const now = useRef(typed);
  now.current = typed;
  useEffect(() => {
    const hear = (event: KeyboardEvent) => !isTaken(event, fields) && now.current(event);
    window.addEventListener("keydown", hear);
    return () => window.removeEventListener("keydown", hear);
  }, [fields]);
}

// The display's own name, large and over everything, for whoever wants to know which one it is. A touch ends it and does nothing else: nobody
// presses what isn't seen.
import { useEffect, useLayoutEffect, useState } from "react";
import "./name.css";

/** Milliseconds that it is there. */
const STAYS = 4000;

/** Ends the name. Undefined: none is there. */
let end: (() => void) | undefined;
/** The fingers that came down on it, until they are up again. */
const held = new Set<number>();
/** What came down last was one of those: the click that a browser makes of it is none. */
let isTaken = false;

function take(event: Event) {
  if (event.cancelable) event.preventDefault();
  event.stopImmediatePropagation();
}

function pointer(event: PointerEvent) {
  const { type, pointerId } = event;
  if (type === "pointerdown") {
    // The first finger: none is down before it. The up of an earlier one can have gone to a web page that the name lay over.
    if (event.isPrimary) held.clear();
    isTaken = end !== undefined || held.size > 0;
    if (isTaken) held.add(pointerId);
    end?.();
  }
  if (!held.has(pointerId)) return;
  if (type === "pointerup" || type === "pointercancel") held.delete(pointerId);
  take(event);
}

// Before anything else on the page listens, so none of it hears of such a touch: neither what is under it, nor the server, for which the
// rules would wait. What is read over USB comes by the same events.
const listening = { capture: true, passive: false };
for (const name of ["pointerdown", "pointermove", "pointerup", "pointercancel"] as const)
  addEventListener(name, pointer, listening);
for (const name of ["touchstart", "touchend", "mousedown", "mouseup", "contextmenu"] as const)
  addEventListener(name, (event) => isTaken && take(event), listening);
// One without a number was made by a key.
addEventListener("click", (event) => isTaken && event.detail > 0 && take(event), listening);
addEventListener(
  "keydown",
  (event) => {
    if (!end) return;
    end();
    take(event);
  },
  listening,
);

/** `named`: another object each time somebody asks. */
export function Name({ named }: { named: { title: string } | undefined }) {
  const [over, setOver] = useState<typeof named>();
  const isThere = named !== undefined && over !== named;
  useLayoutEffect(() => {
    if (!isThere) return;
    end = () => {
      end = undefined;
      setOver(named);
    };
    return () => {
      end = undefined;
    };
  }, [isThere, named]);
  useEffect(() => {
    if (!isThere) return;
    const timer = setTimeout(() => setOver(named), STAYS);
    return () => clearTimeout(timer);
  }, [isThere, named]);
  if (!isThere) return null;
  return (
    <div className="name" role="status">
      {named.title}
    </div>
  );
}

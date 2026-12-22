// A pointer that has something: from when it moves until it is let go. Whatever it is a mouse, a pen or a finger.

interface Follow {
  /** So many px it has to go first: less is a press. */
  slack?: number;
  cursor: string;
  onBegin: () => void;
  onMove: (event: PointerEvent) => void;
  /** `isDone`: it was let go. Otherwise it was given up, and nothing is to happen. Not called when it never began. */
  onEnd: (isDone: boolean) => void;
  /** It was let go before it began: that was a press. */
  onStill?: () => void;
}

/** There is one at a time. */
let stop: ((isDone: boolean) => void) | undefined;

/** Gives up what is dragged now, if anything is. */
export const giveUp = () => stop?.(false);

/**
 * Follows the pointer that came down, also when what it came down on goes away. Escape gives it up, as leaving the window does, and no
 * other key does anything meanwhile.
 */
export function follow(
  { pointerId, clientX, clientY }: PointerEvent,
  { slack = 4, cursor, onBegin, onMove, onEnd, onStill }: Follow,
) {
  giveUp();
  const root = document.documentElement;
  const listening = new AbortController();
  let hasBegun = false;
  const end = (isDone: boolean) => {
    if (listening.signal.aborted) return;
    listening.abort();
    stop = undefined;
    if (!hasBegun) return isDone ? onStill?.() : undefined;
    root.style.cursor = "";
    onEnd(isDone);
  };
  stop = end;
  const hear = <K extends "pointermove" | "pointerup" | "pointercancel" | "pointerdown" | "keydown" | "blur">(
    name: K,
    call: (event: WindowEventMap[K]) => void,
  ) => window.addEventListener(name, call, { capture: true, signal: listening.signal });
  hear("pointermove", (event) => {
    if (event.pointerId !== pointerId) return;
    // It was let go where nobody could tell.
    if (event.buttons === 0) return end(false);
    if (!hasBegun) {
      if (Math.hypot(event.clientX - clientX, event.clientY - clientY) < slack) return;
      hasBegun = true;
      root.setPointerCapture(pointerId);
      root.style.cursor = cursor;
      onBegin();
    }
    onMove(event);
  });
  hear("pointerup", (event) => {
    if (event.pointerId !== pointerId) return;
    // Somebody else can have changed the page since it last moved. This can give it up, and then it has ended.
    if (hasBegun) onMove(event);
    end(true);
  });
  hear("pointercancel", (event) => event.pointerId === pointerId && end(false));
  // Whatever loses the focus on the page is heard here too.
  hear("blur", (event) => event.target === window && end(false));
  const swallow = (event: Event) => {
    if (!hasBegun) return;
    event.preventDefault();
    event.stopPropagation();
  };
  // Another finger chooses nothing meanwhile.
  hear("pointerdown", swallow);
  hear("keydown", (event) => {
    swallow(event);
    if (event.key === "Escape") end(false);
  });
}

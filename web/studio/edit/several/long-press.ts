import { useEffect } from "react";
import { giveUp } from "../../frame/follow.ts";
import { TEXTS } from "../../frame/keys.ts";

/** So long a finger or a pen stays, in ms, and goes no more than so many px meanwhile. */
const [LONG, STILL] = [500, 8];
/** Some browsers make a press with the mouse of it as well, which would close the menu again. So long that is waited for, in ms. */
const CLICK = 100;

/**
 * A long press with a finger asks for the menu, as the right button does. It opens when the finger is lifted, as Windows has it: a menu
 * that is there before closes with that. Not every browser says it by itself, and what one says is left out, so there is one.
 * Not of a pen's side button, which is a right button, and not in a text field, which has the browser's menu.
 */
export function useLongPress() {
  useEffect(() => {
    let at: { id: number; x: number; y: number; since: number } | undefined;
    /** Whether the last press was with another button than the first: with a pen's side button. */
    let isAside = false;
    let timer: ReturnType<typeof setTimeout> | undefined;
    /** Opens the menu. Undefined: none is asked for. */
    let open: (() => void) | undefined;
    const ask = () => {
      clearTimeout(timer);
      open?.();
      open = undefined;
    };
    const isTouch = ({ pointerType }: { pointerType: string }) => pointerType === "touch" || pointerType === "pen";
    const isText = ({ target }: Event) => target instanceof Element && target.closest(TEXTS) !== null;
    const down = (event: PointerEvent) => {
      const { pointerId: id, clientX: x, clientY: y } = event;
      isAside = event.button !== 0;
      // A second finger means something else.
      at = isTouch(event) && !isAside && !at && !isText(event) ? { id, x, y, since: performance.now() } : undefined;
    };
    const moved = ({ pointerId, clientX, clientY }: PointerEvent) => {
      if (at?.id === pointerId && Math.hypot(clientX - at.x, clientY - at.y) > STILL) at = undefined;
    };
    const up = ({ pointerId, pointerType, target }: PointerEvent) => {
      const own = at;
      at = undefined;
      if (own?.id !== pointerId || performance.now() - own.since < LONG) return;
      // It isn't a press as well.
      giveUp();
      const about = { bubbles: true, cancelable: true, composed: true, button: 2, pointerType };
      const asked = new PointerEvent("contextmenu", { ...about, clientX: own.x, clientY: own.y });
      open = () => target?.dispatchEvent(asked);
      timer = setTimeout(ask, CLICK);
    };
    const cancel = () => {
      at = undefined;
    };
    const clicked = (event: MouseEvent) => {
      if (!event.isTrusted || !open) return;
      event.preventDefault();
      event.stopImmediatePropagation();
      clearTimeout(timer);
      timer = setTimeout(ask);
    };
    const own = (event: MouseEvent) => {
      if (!event.isTrusted || !isTouch(event as PointerEvent) || isAside || isText(event)) return;
      event.preventDefault();
      event.stopImmediatePropagation();
    };
    const all = [
      ["pointerdown", down],
      ["pointermove", moved],
      ["pointerup", up],
      ["pointercancel", cancel],
      ["click", clicked],
      ["contextmenu", own],
    ] as [string, EventListener][];
    for (const [name, call] of all) window.addEventListener(name, call, true);
    return () => {
      clearTimeout(timer);
      for (const [name, call] of all) window.removeEventListener(name, call, true);
    };
  }, []);
}

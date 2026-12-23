import { useEffect, useRef } from "react";
import styles from "./tip.module.css";

const GAP = 8;
const RIM = 8;

/** Under what has it, or where that says: at its right side or over it. Never out of the window. */
function put(tip: HTMLElement, by: HTMLElement) {
  const at = by.getBoundingClientRect();
  const { offsetWidth: width, offsetHeight: height } = tip;
  let left = at.left + (at.width - width) / 2;
  let top = at.bottom + GAP;
  if (by.dataset.tipSide === "right") {
    left = at.right + GAP + 4;
    top = at.top + (at.height - height) / 2;
  } else if (by.dataset.tipSide === "top" ? at.top - height - GAP >= RIM : top + height + RIM > innerHeight)
    top = at.top - height - GAP;
  tip.style.left = `${Math.max(RIM, Math.min(innerWidth - width - RIM, left))}px`;
  tip.style.top = `${Math.max(RIM, top)}px`;
}

/**
 * Shows the name of whatever has `data-tip`, when the pointer or the keyboard is on it. There is one for the whole window. A screen
 * reader doesn't need it: what has a tip has a name.
 */
export function Tips() {
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const tip = box.current;
    if (!tip) return;
    let by: HTMLElement | null = null;
    const show = (next: HTMLElement | null) => {
      if (next === by) return;
      by = next;
      // Shown again, it is over a dialog that was opened since.
      tip.hidePopover();
      if (!by?.dataset.tip) return;
      // Its menu is open, and the tip would be over that.
      if (by.ariaHasPopup && by.ariaExpanded === "true") return;
      tip.textContent = by.dataset.tip;
      tip.showPopover();
      put(tip, by);
    };
    const find = (event: Event) => (event.target as Element).closest?.<HTMLElement>("[data-tip]") ?? null;
    /** Something was scrolled, and the pointer hasn't moved since: what goes by under it wasn't pointed at. */
    let isStill = false;
    const over = (event: PointerEvent) => event.pointerType !== "touch" && !isStill && show(find(event));
    const move = (event: PointerEvent) => {
      if (!isStill || (event.movementX === 0 && event.movementY === 0)) return;
      isStill = false;
      over(event);
    };
    const scrolled = () => {
      isStill = true;
    };
    let soon = 0;
    /** The key that was pressed last took the focus somewhere. Otherwise it was given back, and nobody asks what that is. */
    let isGone = false;
    const press = (event: Event) => {
      isGone = event instanceof KeyboardEvent && /^(Tab|Arrow|Home|End)/.test(event.key);
    };
    const focus = (event: Event) => {
      const next = isGone && (event.target as Element).matches(":focus-visible") ? find(event) : null;
      // A menu that closes gives the focus back while it does, and nothing may open in the middle of that.
      cancelAnimationFrame(soon);
      soon = requestAnimationFrame(() => show(next));
    };
    const off = () => {
      cancelAnimationFrame(soon);
      show(null);
    };
    document.addEventListener("pointerover", over);
    document.addEventListener("pointermove", move);
    document.addEventListener("scroll", scrolled, true);
    document.addEventListener("focusin", focus);
    for (const one of ["keydown", "pointerdown"]) document.addEventListener(one, press, true);
    const ends = ["pointerdown", "pointercancel", "keydown", "scroll", "focusout"];
    for (const end of ends) document.addEventListener(end, off, true);
    document.documentElement.addEventListener("pointerleave", off);
    return () => {
      cancelAnimationFrame(soon);
      document.removeEventListener("pointerover", over);
      document.removeEventListener("pointermove", move);
      document.removeEventListener("scroll", scrolled, true);
      document.removeEventListener("focusin", focus);
      for (const one of ["keydown", "pointerdown"]) document.removeEventListener(one, press, true);
      for (const end of ends) document.removeEventListener(end, off, true);
      document.documentElement.removeEventListener("pointerleave", off);
    };
  }, []);
  return <div ref={box} popover="manual" className={styles.tip} aria-hidden="true" />;
}

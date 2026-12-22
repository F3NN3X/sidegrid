import { useEffect, useRef } from "react";
import styles from "./tip.module.css";

const GAP = 8;
const RIM = 8;

/** Beside what has it, or under it. Never out of the window. */
function put(tip: HTMLElement, by: HTMLElement) {
  const at = by.getBoundingClientRect();
  const { offsetWidth: width, offsetHeight: height } = tip;
  let left = at.left + (at.width - width) / 2;
  let top = at.bottom + GAP;
  if (by.dataset.tipSide === "right") {
    left = at.right + GAP + 4;
    top = at.top + (at.height - height) / 2;
  } else if (top + height + RIM > innerHeight) top = at.top - height - GAP;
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
    const over = (event: PointerEvent) => event.pointerType !== "touch" && show(find(event));
    let soon = 0;
    const focus = (event: Event) => {
      const next = (event.target as Element).matches(":focus-visible") ? find(event) : null;
      // A menu that closes gives the focus back while it does, and nothing may open in the middle of that.
      cancelAnimationFrame(soon);
      soon = requestAnimationFrame(() => show(next));
    };
    const off = () => {
      cancelAnimationFrame(soon);
      show(null);
    };
    document.addEventListener("pointerover", over);
    document.addEventListener("focusin", focus);
    const ends = ["pointerdown", "pointercancel", "keydown", "scroll", "focusout"];
    for (const end of ends) document.addEventListener(end, off, true);
    document.documentElement.addEventListener("pointerleave", off);
    return () => {
      cancelAnimationFrame(soon);
      document.removeEventListener("pointerover", over);
      document.removeEventListener("focusin", focus);
      for (const end of ends) document.removeEventListener(end, off, true);
      document.documentElement.removeEventListener("pointerleave", off);
    };
  }, []);
  return <div ref={box} popover="manual" className={styles.tip} aria-hidden="true" />;
}

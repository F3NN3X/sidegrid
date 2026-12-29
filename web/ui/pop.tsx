import { type ComponentProps, useLayoutEffect, useRef } from "react";
import styles from "./pop.module.css";

/** A place in the window: that of a button, or a point where the right button was pressed. */
export type Place = Pick<DOMRect, "left" | "top" | "right" | "bottom">;

interface Props extends Omit<ComponentProps<"div">, "popover" | "onToggle"> {
  /** What it opens beside. */
  by: Element | Place;
  side?: "below" | "right";
  onClose: () => void;
}

const GAP = 6;
const RIM = 8;

/** Where it goes: at the side that is asked for, or at the other one when there is no room, and never out of the window. */
function put(box: HTMLElement, by: Element | Place, side: "below" | "right") {
  const at = by instanceof Element ? by.getBoundingClientRect() : by;
  const { offsetWidth: width, offsetHeight: height } = box;
  const right = innerWidth - width - RIM;
  const bottom = innerHeight - height - RIM;
  let left = at.left;
  let top = at.bottom + GAP;
  if (side === "right") {
    left = at.right + GAP;
    top = at.top;
    if (left > right) left = at.left - width - GAP;
  } else if (top > bottom && at.top - height - GAP >= RIM) top = at.top - height - GAP;
  box.style.left = `${Math.max(RIM, Math.min(right, left))}px`;
  box.style.top = `${Math.max(RIM, Math.min(bottom, top))}px`;
}

/** Something that opens over the rest for a moment. Escape or a press beside it closes it, and the focus goes back to where it was. */
export function Pop({ by, side = "below", onClose, className, children, ...rest }: Props) {
  const box = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const own = box.current;
    if (!own) return;
    own.showPopover();
    put(own, by, side);
    // A small window of its own is gone into, so that it is read out.
    if (own.role === "dialog" && !own.contains(document.activeElement)) own.focus();
    // What is in it can come later, and take more room.
    const observer = new ResizeObserver(() => put(own, by, side));
    observer.observe(own);
    // It goes along with what it stands beside: a window gets another size also without anybody asking, as while it opens. A point where
    // somebody pressed is another place then.
    const moved = () => (by instanceof Element && by.isConnected ? put(own, by, side) : own.hidePopover());
    window.addEventListener("resize", moved);
    /** Tab went on from it to what lies under it. */
    const left = (event: KeyboardEvent) => {
      if (event.key !== "Tab") return;
      requestAnimationFrame(() => {
        const now = document.activeElement;
        if (now !== document.body && now !== by && !own.contains(now)) own.hidePopover();
      });
    };
    document.addEventListener("keydown", left);
    return () => {
      document.removeEventListener("keydown", left);
      observer.disconnect();
      window.removeEventListener("resize", moved);
    };
  }, [by, side]);
  return (
    <div
      ref={box}
      popover="auto"
      tabIndex={-1}
      className={[styles.pop, className].filter(Boolean).join(" ")}
      onToggle={(event) => event.newState === "closed" && onClose()}
      {...rest}
    >
      {children}
    </div>
  );
}

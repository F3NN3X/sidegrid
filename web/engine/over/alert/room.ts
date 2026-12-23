// Where an alert has room: beside the island, as large as that is now. Its text has as many lines as fit there.
import { type RefObject, useLayoutEffect } from "react";

/** Between an alert and the edge of the page, and between it and the island, in px of the screen. */
const [FAR, GAP] = [20, 8];
/** The most lines of one that doesn't take all of the page. */
const LINES: Record<string, number> = { card: 8, banner: 4 };

/** How far the island reaches into the page, from which edge. What it is while it moves isn't asked: what is on it has its last size at once. */
function taken(over: HTMLElement): { edge?: string; far: number } {
  const island = over.querySelector<HTMLElement>(".island:not([data-goes])");
  const [edge, inside] = [island?.dataset.edge, island?.firstElementChild as HTMLElement | null | undefined];
  if (!island || !edge || !inside) return { far: 0 };
  const isSide = edge === "left" || edge === "right";
  const away = Number.parseFloat(getComputedStyle(island).getPropertyValue(edge)) || 0;
  return { edge, far: away + (isSide ? inside.offsetWidth : inside.offsetHeight) };
}

function lay(alert: HTMLElement, over: HTMLElement) {
  const px = Number.parseFloat(over.style.getPropertyValue("--px")) || 1;
  const { edge, far } = taken(over);
  const from = (one: string) => (one === edge ? Math.max(FAR * px, far + GAP * px) : FAR * px);
  for (const one of ["top", "right", "bottom", "left"]) alert.style.setProperty(`--${one}`, `${from(one)}px`);

  const what = alert.querySelector<HTMLElement>(":scope > .what");
  const words = alert.querySelector<HTMLElement>(".text-of");
  if (!what) return;
  const { look = "" } = alert.dataset;
  const { paddingTop, paddingBottom, paddingLeft } = getComputedStyle(alert);
  // All over the page it stands in the middle, so what the island takes at one end is left at the other too.
  const isIdle = over.querySelector('.island[data-mode="idle"]') !== null;
  const isSide = edge === "left" || edge === "right";
  const beside = isIdle && isSide ? Math.max(from(edge) - Number.parseFloat(paddingLeft), 0) : 0;
  alert.style.setProperty("--beside", `${beside}px`);
  if (!words) return;
  // With one line of it all the rest is as high as it will be.
  alert.style.setProperty("--lines", "1");
  const around = Number.parseFloat(paddingTop) + Number.parseFloat(paddingBottom);
  const ends = isIdle && edge && !isSide ? Math.max(2 * from(edge) - around, 0) : 0;
  const high = over.clientHeight - (look === "full" ? ends : from("top") + from("bottom")) - around;
  const more = Math.floor((high - what.offsetHeight) / Math.max(words.offsetHeight, 1));
  alert.style.setProperty("--lines", String(Math.max(Math.min(more + 1, LINES[look] ?? more + 1), 1)));
}

/** `onLaid`: it can lie elsewhere now. */
export function useRoom(node: RefObject<HTMLElement | null>, onLaid: (alert: HTMLElement) => void) {
  // After each time it is drawn: the island can be another node then, and that is seldom.
  useLayoutEffect(() => {
    const alert = node.current;
    const over = alert?.parentElement;
    if (!alert || !over) return;
    const again = () => {
      lay(alert, over);
      onLaid(alert);
    };
    again();
    const seen = new ResizeObserver(again);
    seen.observe(over);
    seen.observe(alert);
    const inside = over.querySelector(".island > .in");
    if (inside) seen.observe(inside, { box: "border-box" });
    return () => seen.disconnect();
  });
}

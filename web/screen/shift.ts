// Moves all of the picture by a px now and then, for panels that burn in: a line that stands still for months is never quite in one place.
import { useEffect } from "react";

/** How far it goes from its place each way, in px, and how long it stays at one, in ms. */
const [FAR, STAYS] = [2, 60_000];

/** All places, each a px from the one before it, and then all the way back. */
const WIDE = FAR * 2 + 1;
const there = Array.from({ length: WIDE * WIDE }, (_, i) => {
  const [row, at] = [Math.floor(i / WIDE), i % WIDE];
  return [(row % 2 ? WIDE - 1 - at : at) - FAR, row - FAR];
});
const PLACES = [...there, ...there.slice(1, -1).reverse()];

/** What moves along reads --shift: see screen.css. */
export function useShift(isOn: boolean) {
  useEffect(() => {
    if (!isOn) return;
    const { style } = document.documentElement;
    let i = 0;
    const move = () => {
      const [x, y] = PLACES[i++ % PLACES.length];
      style.setProperty("--shift", `${x}px ${y}px`);
    };
    move();
    const timer = setInterval(move, STAYS);
    return () => {
      clearInterval(timer);
      style.removeProperty("--shift");
    };
  }, [isOn]);
}

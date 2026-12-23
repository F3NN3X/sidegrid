// How the cards of another page come in, as its theme has it. What stays while the pages change doesn't move.
import type { PageMotion } from "../../formats/types";
import { inSteps } from "../frames";

/** Milliseconds it takes. */
const LASTS = 320;
/** Wider than the card: what falls outside it is seen too. */
const OPEN = "inset(-60px)";

type Way = Exclude<PageMotion extends { style?: infer S } ? S : never, "none" | undefined>;

/** Where they come from. `by` is 1 for a page further on, and -1 for one before. */
const FROM: Record<Way, (by: number) => Keyframe[]> = {
  fade: () => [{ opacity: 0 }, {}],
  slide: (by) => [{ opacity: 0, transform: `translateX(${by * 80}px)` }, {}],
  wipe: (by) => [
    { clipPath: by > 0 ? "inset(-60px 100% -60px -60px)" : "inset(-60px -60px -60px 100%)" },
    { clipPath: OPEN },
  ],
  turn: (by) => [{ opacity: 0, transform: `perspective(1200px) rotateY(${by * 50}deg)` }, {}],
  float: () => [{ opacity: 0, transform: "translateY(28px) scale(0.97)" }, {}],
};

/** Moves them in, and calls `done` when all stand still. Returns how to have them stand still at once. */
export function comeIn(cards: Element[], motion: PageMotion | undefined, by: number, done: () => void): () => void {
  const style = motion?.style;
  const from = style && style !== "none" ? FROM[style] : undefined;
  if (!from || cards.length === 0) return () => {};
  const [first, last] = from(by);
  const all = cards.map((card) => card.animate([{ ...first, easing: "cubic-bezier(0.2, 0.7, 0.2, 1)" }, last], LASTS));
  for (const one of all) inSteps(one);
  let isOver = false;
  void Promise.allSettled(all.map(({ finished }) => finished)).then(() => {
    if (!isOver) done();
  });
  return () => {
    isOver = true;
    for (const one of all) one.cancel();
  };
}

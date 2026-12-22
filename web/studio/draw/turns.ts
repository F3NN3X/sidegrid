// Whose turn it is among the small pictures: only those that can be seen, one after the other when the window has nothing else to do.

/** Milliseconds after which the next one comes in any case. */
const PATIENCE = 500;
/** So many milliseconds out of sight, and it is let go. Until then it is there at once when somebody scrolls back. */
const LONG = 30_000;

/** Milliseconds after a key in which none is begun: who types never waits for one. */
const REST = 250;
let typed = Number.NEGATIVE_INFINITY;
window.addEventListener(
  "keydown",
  () => {
    typed = performance.now();
  },
  true,
);

type Turn = (isMine: boolean) => void;

const all = new Map<Element, Turn>();
/** Those that can be seen and aren't drawn yet. */
const waiting = new Set<Element>();
const drawn = new Set<Element>();
/** Those that are drawn and out of sight. */
const going = new Map<Element, ReturnType<typeof setTimeout>>();
let isPlanned = false;

/** Those further up come first. */
const inOrder = (a: Element, b: Element) => (a.compareDocumentPosition(b) & Node.DOCUMENT_POSITION_FOLLOWING ? -1 : 1);

function plan() {
  if (isPlanned || waiting.size === 0) return;
  isPlanned = true;
  requestIdleCallback(
    () => {
      isPlanned = false;
      const rests = typed + REST - performance.now();
      if (rests > 0) {
        setTimeout(plan, rests);
        return;
      }
      const [next] = [...waiting].sort(inOrder);
      if (!next) return;
      waiting.delete(next);
      drawn.add(next);
      all.get(next)?.(true);
      plan();
    },
    { timeout: PATIENCE },
  );
}

function stay(node: Element) {
  clearTimeout(going.get(node));
  going.delete(node);
}

function letGo(node: Element) {
  stay(node);
  if (drawn.delete(node)) all.get(node)?.(false);
}

const watcher = new IntersectionObserver((entries) => {
  for (const { target, isIntersecting } of entries) {
    stay(target);
    if (!drawn.has(target)) waiting[isIntersecting ? "add" : "delete"](target);
    else if (!isIntersecting) going.set(target, setTimeout(letGo, LONG, target));
  }
  plan();
});

/** Tells `turn` when this one may be drawn, and when not any more. Returns how to leave. */
export function wait(node: Element, turn: Turn): () => void {
  all.set(node, turn);
  watcher.observe(node);
  return () => {
    watcher.unobserve(node);
    all.delete(node);
    waiting.delete(node);
    letGo(node);
  };
}

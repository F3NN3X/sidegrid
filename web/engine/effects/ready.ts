// The effects that come with Sidegrid: scan lines, a dark edge and grain lie still over the page, and glitch and flicker are short moments
// of one card. The browser draws all of them by itself, and there is never more than one moment in a second.
import type { Effects } from "../../formats/types";
import { inSteps } from "../frames";
import { within } from "../theme/paint";

/** Milliseconds between two moments at least, so that none of them together flash. */
const LEAST = 1000;
const MOMENT = 400;
/** Seconds between two of the same, when the theme doesn't say. */
const OFTEN = 20;

const shade = (strength: number) => `rgba(0, 0, 0, ${strength})`;
/** Grey noise, as a tile. */
const [NOISE, TILE] = [
  `url("data:image/svg+xml,${encodeURIComponent(
    '<svg xmlns="http://www.w3.org/2000/svg" width="160" height="160"><filter id="n"><feTurbulence type="fractalNoise" ' +
      'baseFrequency=".8" numOctaves="2" stitchTiles="stitch"/><feColorMatrix values="0 0 0 0 .5 0 0 0 0 .5 0 0 0 0 .5 0 0 0 2 0"/>' +
      '</filter><rect width="160" height="160" filter="url(#n)"/></svg>',
  )}")`,
  160,
];

/** What lies still over the page, as nodes: one for the lines and the edge, and one for the grain. */
export function veils({ scanlines, vignette, grain }: Omit<Effects, "own">): HTMLElement[] {
  const images: string[] = [];
  if (scanlines) {
    // As far from one to the next, and as thick, in px.
    const pitch = within(scanlines.pitch ?? 3, 2, 100) ?? 3;
    const thick = Math.min(within(scanlines.size ?? 1, 0.5, 50) ?? 1, pitch);
    const dark = shade(within(scanlines.strength ?? 0.15, 0, 1) ?? 0);
    images.push(`repeating-linear-gradient(0deg, ${dark} 0 ${thick}px, transparent ${thick}px ${pitch}px)`);
  }
  if (vignette) {
    // How far it reaches in from the edge, in per cent of the way to the middle.
    const from = 100 - (within(vignette.size ?? 45, 0, 100) ?? 45);
    images.push(`radial-gradient(transparent ${from}%, ${shade(within(vignette.strength ?? 0.4, 0, 1) ?? 0)})`);
  }
  const all: HTMLElement[] = [];
  const add = (image: string) => {
    const node = document.createElement("div");
    node.className = "veil";
    node.style.backgroundImage = image;
    all.push(node);
    return node;
  };
  if (images.length > 0) add(images.join(", "));
  if (grain) {
    const node = add(NOISE);
    node.style.opacity = String(within(grain.strength ?? 0.15, 0, 1) ?? 0);
    // How large a grain is, in px.
    node.style.backgroundSize = `${TILE * (within(grain.size ?? 1, 0.5, 10) ?? 1)}px`;
  }
  return all;
}

type Kind = "glitch" | "flicker";
const USUAL: Record<Kind, number> = { glitch: 0.5, flicker: 0.28 };
/** How often a place on the card turns between light and dark in one moment. A script can do it there as well, so it is told. */
const TURNS: Record<Kind, number> = { glitch: 4, flicker: 2 };

function framesOf(kind: Kind, strength: number): [Keyframe[], KeyframeAnimationOptions] {
  if (kind === "flicker") return [[{}, { opacity: 1 - strength }, {}], { duration: MOMENT }];
  const aside = (px: number) => `translateX(${px * strength}px)`;
  const strips: Keyframe[] = [
    { offset: 0, clipPath: "inset(0 0 60% 0)", transform: aside(-12) },
    { offset: 0.3, clipPath: "inset(45% 0 20% 0)", transform: aside(14) },
    { offset: 0.6, clipPath: "inset(70% 0 0 0)", transform: aside(-6) },
    { offset: 1, clipPath: "inset(0 0 0 0)", transform: "none" },
  ];
  // From one strip straight to the next.
  return [strips.map((strip) => ({ ...strip, easing: "steps(1)" })), { duration: MOMENT }];
}

/** The moments of a page: one card at a time, each kind as often as the theme says. */
export class Moments {
  readonly #due: { kind: Kind; every: number; strength: number; at: number }[] = [];
  readonly #cards: () => HTMLElement[];
  readonly #told: (card: HTMLElement, turns: number) => void;
  #last = Number.NEGATIVE_INFINITY;
  #timer: ReturnType<typeof setTimeout> | undefined;
  #running: Animation | undefined;

  constructor(
    effects: Omit<Effects, "own">,
    cards: () => HTMLElement[],
    told: (card: HTMLElement, turns: number) => void,
  ) {
    [this.#cards, this.#told] = [cards, told];
    for (const kind of ["glitch", "flicker"] as const) {
      const effect = effects[kind];
      if (!effect) continue;
      const every = Math.max((within(effect.every ?? OFTEN, 0, 600) ?? OFTEN) * 1000, LEAST);
      const strength = within(effect.strength ?? USUAL[kind], 0, 1) ?? USUAL[kind];
      this.#due.push({ kind, every, strength, at: performance.now() + every / 2 });
    }
    this.go();
  }

  /** Goes on, when the page can be seen again. */
  go() {
    clearTimeout(this.#timer);
    const next = this.#due.toSorted((a, b) => a.at - b.at)[0];
    if (!next) return;
    const at = Math.max(next.at, this.#last + LEAST);
    this.#timer = setTimeout(
      () => {
        const now = performance.now();
        [next.at, this.#last] = [now + next.every, now];
        const cards = this.#cards();
        const card = cards[Math.floor(Math.random() * cards.length)];
        this.#running = card?.animate(...framesOf(next.kind, next.strength));
        if (this.#running) inSteps(this.#running);
        if (card) this.#told(card, TURNS[next.kind]);
        this.go();
      },
      Math.max(at - performance.now(), 0),
    );
  }

  stop() {
    clearTimeout(this.#timer);
    this.#running?.cancel();
    this.#running = undefined;
  }
}

// The largest size at which everything in a card can be read. All cards go in step: every size is written, then every one is measured, so
// the browser lays the page out once a step and not once a card. It runs when a card, its box or its parts are others, never because a
// value is: every number has the room of the widest it can become.

/** The sizes there are, against the normal one. */
const [SMALLEST, LARGEST] = [0.3, 3.2];
/** Down to here text gives the most. Below it, numbers give as much as they have to. */
const TIGHT = 0.6;
/** Halving seven times finds it to about 2 %. */
const STEPS = 7;
/** What a drawing and a graph keep of the size they have beside text of the normal size. */
const [DRAWING, GRAPH] = [0.85, 0.7];
/** Text larger than this is a poster. */
const TEXT = 2;

interface Card {
  body: HTMLElement;
  /** What may go, each with its number, the first to go first. */
  drops: [order: number, node: Element][];
  /** Texts from a value that were cut at the normal size already. They are as long as they are. */
  cut: Set<Element>;
  /** Drawings, with the least they keep of their size. */
  drawings: [node: HTMLElement, width: number, height: number][];
  low: number;
  high: number;
  /** Something in it threw. It is shown as it is. */
  hasFailed?: boolean;
}

/** Does it with each card that still goes along. One that throws keeps none of the others from being seen. */
function each(cards: Card[], run: (card: Card) => void) {
  for (const card of cards) {
    if (card.hasFailed) continue;
    try {
      run(card);
    } catch (error) {
      card.hasFailed = true;
      console.error("The size of a card can't be found:", error);
    }
  }
}

/** Those for which it is so. */
function only(cards: Card[], is: (card: Card) => boolean): Card[] {
  const found: Card[] = [];
  each(cards, (card) => {
    if (is(card)) found.push(card);
  });
  return found;
}

/** Numbers follow the size, text about half of it and headings less. When it's tight, text gives first: engine.css has its least. */
function scales(size: number): [number: number, text: number, heading: number] {
  const up = size - 1;
  if (up > 0) return [size, Math.min(1 + up * 0.6, TEXT), Math.min(1 + up * 0.45, 1.6)];
  const least = 1 - (1 - TIGHT) * 0.6;
  return [size > TIGHT ? 1 + up * 0.6 : (least * size) / TIGHT, size, size];
}

function write({ body }: Card, size: number) {
  const [number, text, heading] = scales(size);
  body.style.setProperty("--number", number.toFixed(3));
  body.style.setProperty("--text", text.toFixed(3));
  body.style.setProperty("--heading", heading.toFixed(3));
}

/** Whether what is in it sticks out. */
const isFull = (node: Element) => node.scrollWidth > node.clientWidth + 1 || node.scrollHeight > node.clientHeight + 2;

const inside = document.createRange();
/** Whether a text isn't whole. A part of a px is enough for the browser to put dots in the place of its last letters. */
function isCut(text: Element): boolean {
  if (text.matches("[data-lines]")) return isFull(text);
  inside.selectNodeContents(text);
  return inside.getBoundingClientRect().width > text.getBoundingClientRect().width + 0.02;
}

/** Whether nothing sticks out of its place. */
function fits({ body, cut, drawings }: Card): boolean {
  for (const node of body.querySelectorAll(".row, .col, .number, .stat")) if (isFull(node)) return false;
  for (const node of body.querySelectorAll(".text")) if (!cut.has(node) && isCut(node)) return false;
  return (
    !isFull(body) && drawings.every(([node, width, height]) => node.offsetWidth >= width && node.offsetHeight >= height)
  );
}

function cardOf(body: HTMLElement): Card {
  return { body, drops: [], cut: new Set(), drawings: [], low: 1, high: 1 };
}

/** Shows all of it, at this size. */
function show(card: Card, size: number) {
  card.drops = [...card.body.querySelectorAll("[data-drop]")].map((node) => {
    node.removeAttribute("data-dropped");
    return [Number(node.getAttribute("data-drop")), node];
  });
  card.drops.sort(([a], [b]) => b - a);
  for (const node of card.body.querySelectorAll("[data-cut]")) node.removeAttribute("data-cut");
  card.cut.clear();
  write(card, size);
}

/** A name that comes from a value is as long as it is: when it's cut now, it doesn't hold up the rest. */
function allow(card: Card) {
  for (const node of card.body.querySelectorAll(".text[data-live]")) if (isCut(node)) card.cut.add(node);
}

/** The next that may go: all with the same number at once. */
function drop({ drops }: Card) {
  const [order] = drops[0];
  while (drops[0]?.[0] === order) drops.shift()?.[1].setAttribute("data-dropped", "");
}

/** Drawings keep most of their size, however large the text beside them can become. */
function hold(card: Card) {
  const all = card.body.querySelectorAll<HTMLElement>(".gauge, .trend");
  card.drawings = [...all].map((node) => {
    const least = node.matches(".trend") ? GRAPH : DRAWING;
    return [node, node.offsetWidth * least, node.offsetHeight * least];
  });
}

/** Takes away what may go, until each card has room for the rest at this size. Gives those that still have none. */
function shed(cards: Card[], size: number): Card[] {
  each(cards, (card) => show(card, size));
  let full = cards;
  while (full.length > 0) {
    each(full, allow);
    full = only(full, (card) => !fits(card) && card.drops.length > 0);
    each(full, drop);
  }
  each(cards, (card) => {
    for (const node of card.cut) node.setAttribute("data-cut", "");
  });
  return only(cards, (card) => !fits(card));
}

/** Finds the size of each card. What may go goes first, then the rest is made as large as it can be. */
export function fitAll(bodies: Iterable<HTMLElement>) {
  // One without a size isn't shown.
  const cards = [...bodies].filter((body) => body.isConnected && body.clientHeight > 0).map(cardOf);
  // When not even what has to stay has room, what went wasn't in the way: it is tried again with smaller text.
  let rest = cards;
  let above = LARGEST;
  for (const size of [1, TIGHT, SMALLEST]) {
    for (const card of rest) [card.low, card.high] = [size, above];
    rest = shed(rest, size);
    above = size;
  }
  each(cards, hold);
  for (let step = 0; step < STEPS; step++) {
    each(cards, (card) => write(card, (card.low + card.high) / 2));
    each(cards, (card) => {
      const size = (card.low + card.high) / 2;
      if (fits(card)) card.low = size;
      else card.high = size;
    });
  }
  for (const card of cards) {
    write(card, card.low);
    card.body.setAttribute("data-fitted", "");
  }
}

/** Collects the cards that ask, and finds all their sizes in one go. */
export class Fitter {
  #asked = new Set<HTMLElement>();
  #isReady = false;
  /** How often it ran, for who looks whether a value ever makes it run. */
  runs = 0;
  readonly #ran: (runs: number) => void;

  constructor(ran: (runs: number) => void) {
    this.#ran = ran;
    // Text is as wide as its font, so the fonts have to be there.
    void document.fonts.ready.then(() => {
      this.#isReady = true;
      this.#run();
    });
  }

  ask(body: HTMLElement) {
    if (this.#asked.size === 0) queueMicrotask(() => this.#run());
    this.#asked.add(body);
  }

  #run() {
    if (!this.#isReady || this.#asked.size === 0) return;
    const asked = [...this.#asked];
    this.#asked.clear();
    fitAll(asked);
    this.#ran(++this.runs);
  }
}

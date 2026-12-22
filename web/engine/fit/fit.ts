// The largest size at which everything in a card can be read. All cards go in step (steps.ts), and what was found is remembered (key.ts). It
// runs when a card, its box, its theme or its parts are others, never because a value is: every number has the room of the widest it can
// become. What a value changes in a row of a list keeps the size there is, and only the rows are counted again.
import { type Answer, find, plain, put, putAgain, recount } from "./card";
import { type About, keyOf } from "./key";
import { partsIn } from "./measure";
import { type Going, inStep, type Steps } from "./steps";

/** How many answers are kept. A page has about ten. */
const MOST = 300;

/** What a card asks for: its size, its size for the parts that came later, or how many rows there is room for. */
type Asked = "size" | "again" | "rows";
const WEIGHT: Asked[] = ["again", "rows", "size"];

/** Collects the cards that ask, and answers all of them in one go. */
export class Fitter {
  readonly #cards = new Map<HTMLElement, About>();
  readonly #asked = new Map<HTMLElement, Asked>();
  /** Who hears what was found of a card, each time its size is. */
  readonly #told = new Map<HTMLElement, (answer: Answer) => void>();
  /** How each card is drawn now. */
  readonly #drawn = new Map<HTMLElement, Answer>();
  /** Those whose size can't be found. It isn't looked for again until the card, its box, its theme or its parts are others. */
  readonly #plain = new Set<HTMLElement>();
  /** Those that took too long beside the others, and go on by themselves. */
  readonly #late = new Map<HTMLElement, Steps>();
  /** The answers there were, the last one last. */
  readonly #known = new Map<string, Answer>();
  /** What of the theme decides sizes. Until there is one, nothing has a size. */
  #theme: string | undefined;
  /** How often it looked for a size, for who looks whether a value ever makes it. */
  runs = 0;
  readonly #ran: (runs: number) => void;

  constructor(ran: (runs: number) => void) {
    this.#ran = ran;
  }

  /** Takes a card, or says something else of one. Returns how to let it go. */
  take(body: HTMLElement, about: About, found?: (answer: Answer) => void): () => void {
    this.#cards.set(body, about);
    if (found) this.#told.set(body, found);
    this.#plain.delete(body);
    this.ask(body);
    return () => {
      for (const all of [this.#cards, this.#asked, this.#drawn, this.#plain, this.#late, this.#told]) all.delete(body);
    };
  }

  /** Its parts are others. */
  ask(body: HTMLElement, what: Asked = "size") {
    if (this.#asked.size === 0) queueMicrotask(() => this.#run());
    const had = this.#asked.get(body) ?? what;
    this.#asked.set(body, WEIGHT.indexOf(what) > WEIGHT.indexOf(had) ? what : had);
  }

  /** Another theme has other sizes for everything: its fonts, how its text is written, and what it leaves free. */
  wears(theme: string) {
    if (theme === this.#theme) return;
    this.#theme = theme;
    this.#plain.clear();
    for (const body of this.#cards.keys()) this.ask(body);
  }

  #run() {
    if (this.#theme === undefined || this.#asked.size === 0) return;
    const asked = [...this.#asked];
    this.#asked.clear();
    const all: Going[] = [];
    let isSize = false;
    for (const [body, what] of asked) {
      const about = this.#cards.get(body);
      if (!about || about.width === 0 || about.height === 0) continue;
      // One that is still looking counts its rows at the end.
      if (what !== "size" && this.#late.has(body)) continue;
      const answer = this.#drawn.get(body);
      if (answer && what === "again") putAgain(partsIn(body), answer);
      else if (answer && what === "rows") all.push(this.#going(body, this.#rows(body, answer), false));
      else {
        // Other parts, such as another number of rows, can have room where those before had none.
        this.#plain.delete(body);
        isSize = true;
        all.push(this.#going(body, this.#steps(body, about), true));
      }
    }
    inStep(all, () => this.#settle());
    if (isSize) this.#ran(++this.runs);
  }

  /** Has the page laid out. */
  #settle = () => this.#cards.keys().next().value?.offsetHeight;

  #going(body: HTMLElement, steps: Steps, isSize: boolean): Going {
    const failed = (error: unknown) => {
      console.error("The size of a card can't be found:", error);
      body.setAttribute("data-fitted", "");
      const about = this.#cards.get(body);
      if (!about || !isSize) return;
      this.#plain.add(body);
      this.#drawn.set(body, plain(about.scale));
      this.ask(body, "rows");
    };
    this.#late.delete(body);
    const late = () => {
      this.#late.set(body, steps);
      // The others are drawn first.
      setTimeout(() => {
        if (this.#late.get(body) !== steps) return;
        this.#late.delete(body);
        inStep([{ steps, failed }], this.#settle);
      });
    };
    return { steps, failed, late };
  }

  *#rows(body: HTMLElement, answer: Answer): Steps {
    yield* recount(partsIn(body), answer);
  }

  *#steps(body: HTMLElement, about: About): Steps {
    const key = keyOf(this.#theme ?? "", about, body);
    const { min, width, height, scale } = about;
    const isSmall = min && (width < min.width || height < min.height);
    const answer = this.#known.get(key) ?? (yield* find(body, scale, isSmall));
    put(partsIn(body), answer);
    this.#drawn.set(body, answer);
    body.setAttribute("data-fitted", "");
    this.#told.get(body)?.(answer);
    // The one that was used last goes last.
    this.#known.delete(key);
    this.#known.set(key, answer);
    if (this.#known.size > MOST) this.#known.delete(this.#known.keys().next().value as string);
  }
}

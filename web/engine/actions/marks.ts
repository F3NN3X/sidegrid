// What a key says of itself: that it has to be held or touched again, that its command is running, done or failed, and why. The mark stands
// on the key, and the words beside it, over everything else. All of it goes by itself.
import { mark } from "../write";
import type { Fingers } from "./fingers";
import { plain } from "./plain";

export type Doing = "running" | "done" | "failed" | "hold" | "again";

/** Milliseconds a mark stays that nothing else ends. */
const STAYS: Partial<Record<Doing, number>> = { done: 900, failed: 5000 };
/** Between the words and their key, and to the edge of the page, in px. */
const GAP = 6;

export class Marks {
  readonly #node: Element;
  readonly #fingers: Fingers;
  #sign: HTMLElement | undefined;
  #words: HTMLElement | undefined;
  #timer: ReturnType<typeof setTimeout> | undefined;

  constructor(node: Element, fingers: Fingers) {
    this.#node = node;
    this.#fingers = fingers;
  }

  /** `lasts` is how long it stays, or with `hold` how long that takes. */
  show(doing: Doing, { say, lasts = STAYS[doing] }: { say?: string; lasts?: number } = {}) {
    this.clear();
    const sign = document.createElement("i");
    sign.className = "sign-of";
    sign.setAttribute("aria-hidden", "true");
    // Not inherited: what a theme draws on stands between the two.
    if (doing === "hold" || doing === "again") sign.style.borderRadius = getComputedStyle(this.#node).borderRadius;
    if (doing === "hold") sign.style.setProperty("--lasts", `${lasts}ms`);
    this.#node.append(sign);
    this.#sign = sign;
    mark(this.#node, "data-doing", doing);
    mark(this.#node, "aria-busy", doing === "running" ? "true" : undefined);
    if (say) this.say(say, doing === "failed");
    if (lasts && doing !== "hold") this.#timer = setTimeout(() => this.clear(), lasts);
  }

  /** Words beside the key, with no mark on it. */
  say(say: string, isBad = false, lasts?: number) {
    const { layer } = this.#fingers;
    this.#words?.remove();
    if (!layer) return;
    const words = document.createElement("p");
    words.setAttribute("role", isBad ? "alert" : "status");
    mark(words, "data-bad", isBad ? "" : undefined);
    words.textContent = say.split("\n").map(plain).join("\n");
    layer.append(words);
    this.#words = words;
    const [page, key, own] = [layer, this.#node, words].map((one) => one.getBoundingClientRect());
    // What is too long for the page loses its end, and not its beginning.
    const within = (at: number, long: number, room: number) => Math.max(GAP, Math.min(at, room - long - GAP));
    const above = key.top - page.top - own.height - GAP;
    const top = above >= GAP ? above : key.bottom - page.top + GAP;
    // Where the page is shown smaller than it is, a px of it is less than one here.
    const by = page.width / layer.offsetWidth || 1;
    words.style.left = `${within(key.left - page.left + (key.width - own.width) / 2, own.width, page.width) / by}px`;
    words.style.top = `${within(top, own.height, page.height) / by}px`;
    if (lasts) {
      clearTimeout(this.#timer);
      this.#timer = setTimeout(() => this.clear(), lasts);
    }
  }

  clear() {
    clearTimeout(this.#timer);
    this.#sign?.remove();
    this.#words?.remove();
    this.#sign = undefined;
    this.#words = undefined;
    for (const name of ["data-doing", "aria-busy"]) mark(this.#node, name, undefined);
  }
}

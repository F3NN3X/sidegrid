// The effects of a stage: what lies still over it, the short moments of a card, and the scripts, which run in a worker of their own. It
// looks at what the page wears and starts only what that has. With another theme, size, palette or page nothing of the one before stays.
import type { WireAlert, WireOwnScreen } from "../../formats/types";
import { frameTime, onFrames } from "../frames";
import type { Item } from "../grid/place";
import { canRun, type Scripts } from "../scripts/scripts";
import type { Source } from "../source";
import type { Outfit } from "../theme/wardrobe";
import { type Read, readCards, roundOf, stateOf, without } from "./cards";
import { MOST_PIXELS } from "./limits";
import type { Loads } from "./loads";
import type { Happened, Scene, Size } from "./messages";
import { knownOf, type Plan, planOf, type Wanted } from "./plan";
import { Moments, veils } from "./ready";
import { Run } from "./run";

/** What is on the page now. */
export interface Now {
  source: Source;
  own: WireOwnScreen;
  page?: string;
  outfit?: Outfit;
  items: Item[];
  size?: Size;
  loads: Loads;
  /** The worker that scripts run in. */
  scripts: Scripts;
  alert?: Pick<WireAlert, "id" | "severity">;
  /** The display shows nothing at all now. */
  isDark?: boolean;
}

/** Milliseconds between one card that comes and the next, when the theme doesn't say. */
const STAGGER = 60;

const wantedOf = ({ display }: WireOwnScreen, isLess: boolean): Wanted => {
  if (display.effects === "none") return "none";
  return isLess || display.effects === "calm" ? "calm" : "full";
};

/** Everything that decides which effects there are. With another of these they begin again. */
const keyOf = ({ use, whole: { effects } }: Outfit, wanted: Wanted) =>
  JSON.stringify([use, effects?.version, effects?.options, effects?.made, effects?.off, wanted]);

export class EffectsOf {
  #slot: HTMLElement | undefined;
  #now: Now | undefined;
  #key = "";
  #run: Run | undefined;
  #moments: Moments | undefined;
  #still: HTMLElement[] = [];
  /** Takes away everything that listens. */
  #listening: AbortController | undefined;
  /** The cards as the scripts know them, and which those are. */
  #read: Read | undefined;
  #cardsOf = "";
  #pageOf: string | undefined;
  /** Cards that are fuller or emptier than they were. */
  #loads: { card: string; isUp: boolean }[] = [];
  #frame: number | undefined;
  #isMoved = false;
  /** How many px of the display there were for each of the page's when the scripts were told of it. */
  #scale = 1;

  /** Draws the effects for this into `slot`, a node of the stage. */
  show(slot: HTMLElement | null, now: Now) {
    const before = this.#now;
    this.#now = now;
    if (!slot || !now.outfit || !now.size) return this.#clear();
    const isLess = matchMedia(LESS).matches;
    const wanted = wantedOf(now.own, isLess);
    const key = keyOf(now.outfit, wanted);
    if (key !== this.#key || slot !== this.#slot) {
      this.#clear();
      [this.#key, this.#slot] = [key, slot];
      const plan = planOf(now.outfit, wanted);
      if (plan) this.#begin(plan, slot);
    }
    if (!this.#listening) return;
    if (before && before.isDark !== now.isDark) this.#seen();
    this.#reach();
    if (!this.#run) return;
    if (before?.outfit !== now.outfit) this.#run.tell({ palette: now.outfit.whole.palette });
    if (before?.size !== now.size || devicePixelRatio !== this.#scale) this.#run.tell({ size: this.#sizeOf(now.size) });
    if (now.alert && before?.alert?.id !== now.alert.id)
      this.#run.tell({ events: [{ name: "alert", to: now.alert.severity }] });
    this.#moved();
  }

  /** Sharp on a display with fine px, but no more of them than there may be. */
  #sizeOf({ width, height }: Size): Scene["size"] {
    this.#scale = devicePixelRatio;
    const most = Math.sqrt(MOST_PIXELS / Math.max(width * height, 1));
    return { width, height, scale: Math.min(this.#scale, most) };
  }

  close() {
    this.#clear();
    this.#now = undefined;
  }

  #clear() {
    if (this.#frame !== undefined) cancelAnimationFrame(this.#frame);
    this.#run?.close();
    this.#moments?.stop();
    this.#listening?.abort();
    for (const node of this.#still) node.remove();
    this.#slot?.parentElement?.removeAttribute("data-on-cards");
    if (this.#now) this.#now.loads.heard = undefined;
    this.#run = this.#moments = this.#listening = this.#read = this.#frame = this.#slot = this.#pageOf = undefined;
    [this.#still, this.#loads, this.#key, this.#cardsOf] = [[], [], "", ""];
  }

  #begin(plan: Plan, slot: HTMLElement) {
    this.#still = veils(plan.ready);
    slot.append(...this.#still);
    const { glitch, flicker } = plan.ready;
    const hasScripts = plan.scripts.length > 0 && canRun();
    // Also when there is nothing now: what is left out for less motion comes back without it.
    this.#listening = new AbortController();
    const { signal } = this.#listening;
    const again = () => this.#now && this.show(this.#slot ?? null, this.#now);
    matchMedia(LESS).addEventListener("change", again, { signal });
    // The page is another size in px when it is zoomed, or on another display.
    addEventListener("resize", again, { signal });
    if (glitch || flicker)
      this.#moments = new Moments(
        plan.ready,
        () => this.#open(),
        ({ offsetLeft: x, offsetTop: y, offsetWidth: w, offsetHeight: h }, turns) =>
          this.#run?.tell({ moment: { at: { x, y, w, h }, turns } }),
      );
    if (hasScripts) this.#play(plan, slot, signal);
    document.addEventListener("visibilitychange", () => this.#seen(), { signal });
    this.#seen();
  }

  /** What nobody sees isn't drawn. */
  #seen() {
    const isHidden = document.hidden || this.#now?.isDark === true;
    this.#run?.tell({ isHidden });
    if (isHidden) this.#moments?.stop();
    else this.#moments?.go();
  }

  #play({ scripts, level }: Plan, slot: HTMLElement, signal: AbortSignal) {
    const { source, outfit, loads, size, scripts: worker } = this.#now as Now & { outfit: Outfit };
    const { use, whole } = outfit;
    const [{ version, options } = { version: "", options: {} }, { images }] = [whole.effects, whole.files];
    const stage = slot.parentElement as HTMLElement;
    const say = (line: string) => console.info(`${use}: ${line}`);
    if (scripts.some(({ layer }) => layer === "cards")) stage.setAttribute("data-on-cards", "");
    this.#run = new Run({
      worker,
      of: `${use} ${version}`,
      slot,
      scripts,
      level,
      options,
      known: knownOf(outfit),
      image: async (name) => (images.includes(name) ? source.themeFile({ use, version }, `images/${name}`) : undefined),
      scene: () => ({
        size: this.#sizeOf(this.#now?.size ?? (size as Size)),
        palette: this.#now?.outfit?.whole.palette,
        cards: this.#read?.cards,
        least: frameTime(),
        isNew: true,
        events: this.#read?.cards.map(({ id }) => this.#arrives(id, id)),
      }),
      stopped: ({ name }, why) => say(`The effect "${name}" was stopped: ${why}.`),
      rests: ({ name }, why, minutes) => say(`Effect "${name}" paused for ${minutes} minutes: ${why}.`),
      failed: (why) => say(`The effects can't run here: ${why}.`),
    });
    onFrames(() => this.#run?.tell({ least: frameTime() }), signal);
    loads.heard = (card, isUp) => {
      this.#loads.push({ card, isUp });
      this.#later();
    };
    const touched = ({ clientX, clientY }: PointerEvent) => {
      const { left, top, width } = stage.getBoundingClientRect();
      const zoom = stage.offsetWidth / width || 1;
      this.#run?.tell({ events: [{ name: "touch", x: (clientX - left) * zoom, y: (clientY - top) * zoom }] });
    };
    stage.addEventListener("pointerdown", touched, { signal, capture: true, passive: true });
    // A card says on itself what it means, and the stage how often it looked for sizes: then its texts stand elsewhere.
    const states = new MutationObserver((all) => {
      if (all.some(({ target }) => (target as Element).classList.contains("card"))) this.#later();
    });
    states.observe(stage, { subtree: true, attributeFilter: ["data-state"] });
    const fits = new MutationObserver(() => this.#moved());
    const host = (slot.getRootNode() as ShadowRoot).host;
    fits.observe(host, { attributeFilter: ["data-fits"] });
    signal.addEventListener("abort", () => {
      states.disconnect();
      fits.disconnect();
    });
  }

  #arrives(card: number, place: number): Happened {
    const stagger = this.#now?.outfit?.whole.motion.arrival?.stagger ?? STAGGER;
    return { name: "arrive", card, after: place * stagger };
  }

  #quiet = () => (this.#now?.items ?? []).filter(({ card, isClear }) => card.effects === false || isClear);

  /** The cards that may have a moment. */
  #open(): HTMLElement[] {
    const quiet = new Set(this.#quiet().map(({ card }) => card.id));
    const all = this.#slot?.parentElement?.querySelectorAll<HTMLElement>(".card:not([data-floats])") ?? [];
    return [...all].filter(({ dataset }) => !quiet.has(dataset.card ?? ""));
  }

  /** Leaves out the cards that want no effects, and under a text those that are one piece with it. */
  #reach() {
    const { size } = this.#now ?? {};
    if (!size || !this.#slot) return;
    const quiet = this.#quiet().map(({ card, box }) => {
      const node = this.#slot?.parentElement?.querySelector(`.card[data-card="${CSS.escape(card.id)}"]`);
      return { x: box.left, y: box.top, w: box.width, h: box.height, round: node ? roundOf(node) : 0 };
    });
    const { style } = this.#slot;
    // Without any the property is gone, and nothing is left out.
    style.setProperty("--reach", without(quiet, size));
    style.setProperty("--reach-cards", without([...quiet, ...(this.#read?.closed ?? [])], size));
  }

  #moved() {
    this.#isMoved = true;
    this.#later();
  }
  /** Looks at the cards once, before the next picture. */
  #later() {
    this.#frame ??= requestAnimationFrame(() => {
      this.#frame = undefined;
      this.#look();
    });
  }

  #look() {
    const { outfit, items, loads, page } = this.#now ?? {};
    const stage = this.#slot?.parentElement;
    if (!outfit || !items || !loads || !stage || !this.#run) return;
    const before = this.#read;
    if (this.#isMoved || !before) {
      const quiet = new Set(this.#quiet().map(({ card }) => card.id));
      this.#read = readCards(stage, { quiet, load: loads.of });
      this.#isMoved = false;
      this.#reach();
    } else {
      const cards = before.cards.map((card, i) => {
        const node = before.nodes[i];
        return { ...card, state: stateOf(node), load: loads.of(node.dataset.card ?? "") };
      });
      this.#read = { ...before, cards };
    }
    const { cards, nodes } = this.#read;
    const ids = nodes.map(({ dataset }) => dataset.card ?? "");
    const [cardsOf, had] = [JSON.stringify(ids), new Set(before?.nodes.map(({ dataset }) => dataset.card))];
    const isNew = cardsOf !== this.#cardsOf || page !== this.#pageOf;
    [this.#cardsOf, this.#pageOf] = [cardsOf, page];
    const events: Happened[] = [];
    if (isNew) {
      // What stays while the pages change was there already.
      const come = cards.filter(({ id }) => !had.has(ids[id]));
      events.push(...come.map(({ id }, place) => this.#arrives(id, place)));
    } else {
      for (const { id, state } of cards)
        if (state !== before?.cards[id]?.state) events.push({ name: "state", card: id, to: state });
      for (const { card, isUp } of this.#loads)
        if (ids.includes(card)) events.push({ name: "change", card: ids.indexOf(card), up: isUp });
    }
    this.#loads = [];
    if (!isNew && events.length === 0 && JSON.stringify(cards) === JSON.stringify(before?.cards)) return;
    this.#run.tell({ cards, events, ...(isNew && { isNew }) });
  }
}

const LESS = "(prefers-reduced-motion: reduce)";

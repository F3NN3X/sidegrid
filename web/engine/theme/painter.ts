// Draws on the parts of a stage what a theme says and CSS has nothing for: odd shapes, ornaments, and a frame round the cards. A part is
// drawn again only for another size, state or theme, never for a value.
import type { Box } from "../../formats/types";
import type { Free } from "../grid/place";
import { isDrawn, isDressed } from "./box";
import type { Palette } from "./colors";
import { asPicture } from "./drawing";
import { chosenOn, type ShapedLook, shapedBox } from "./look";
import { type Dressing, ornament } from "./ornament";
import { cornersOf, outline, type Size } from "./shape";
import { type Boxed, boxesOf, type Own, surfaced } from "./sheet";
import { node as made, surface } from "./surface";
import { hasUnder, underOf } from "./under";
import type { Outfit } from "./wardrobe";

/** A tile with something over it that has its shape: see box.css. */
const SHINING = "[data-gloss], [data-press]";

interface Held {
  part: string;
  seed: number;
  size?: Size;
  /** What it was drawn for. */
  key?: string;
  /** How many nodes the drawings on it have. */
  nodes: number;
  /** Small things on a card, each with its place in it. What stands there goes before them. */
  small: [node: HTMLElement, place: DOMRect][];
}

/** An ornament that takes less of a card than this is a small thing, and not something the content stands on. */
const SMALL = 0.12;
/** What a card shows. Of a text only its letters count. */
const CONTENT = `.value:not(.room), .bar, .symbol, .gauge, .rings, .blocks, .clock, .compass, .sunpath, .plot, .axis > span, .times > span, .meter, .spectrum, .heat, .art,
  .picture, .line, .share, .toggle, .fader, .hours > span, [data-part=button], [data-part=tile], [data-part=block], [data-part=icon]`;

/** The most nodes there are in the drawings on the boxes of a page, all together: each box has copies of its own. */
const MOST_NODES = 20_000;

/** A card, as far as what is drawn on it goes. */
export interface Dressable {
  name: string;
  /** How far it is to what is next there. */
  free: Free;
  /** Its colours, when they aren't the theme's. */
  palette?: Palette;
  /** What was chosen for how it is shaped. */
  look?: ShapedLook;
}
export interface Dressables {
  cards: ReadonlyMap<string, Dressable>;
  /** How far it is from the edges of the page to the cards. */
  inside: Free;
  page: Size;
}
const NOBODY: Dressables = {
  cards: new Map(),
  inside: { left: 0, top: 0, right: 0, bottom: 0 },
  page: { width: 0, height: 0 },
};

/** The same number for the same name. */
const seedOf = (name: string) => [...name].reduce((sum, letter) => (sum * 31 + letter.charCodeAt(0)) % 100_003, 7);

export class Painter {
  readonly #root: ShadowRoot;
  readonly #held = new Map<Element, Held>();
  readonly #sizes: ResizeObserver;
  readonly #changes: MutationObserver;
  #outfit: Outfit | undefined;
  #boxes = new Map<string, Boxed[]>();
  #selector = "";
  #all = NOBODY;
  /** The frame of the theme round a card, by what the card is and by its own colours. */
  readonly #frames = new Map<string, string>();
  #frame = 0;

  constructor(root: ShadowRoot) {
    this.#root = root;
    this.#sizes = new ResizeObserver((entries) => this.#sized(entries));
    this.#changes = new MutationObserver(() => this.#look());
  }

  /** Another theme is on, or other cards are there. */
  wear(outfit: Outfit, all: Dressables) {
    if (outfit === this.#outfit && all === this.#all) return;
    [this.#outfit, this.#all] = [outfit, all];
    this.#frames.clear();
    this.#boxes = boxesOf(outfit.whole);
    // A frame of the theme's own goes round every card.
    if (outfit.kit.own("card")?.frame && !this.#boxes.has("card")) this.#boxes.set("card", []);
    this.#selector = [...this.#boxes.keys()].map((part) => `[data-part="${part}"]`).join(", ");
    this.#changes.disconnect();
    // Each says its size once more, when the page is laid out in this theme.
    this.#sizes.disconnect();
    for (const held of this.#held.values()) held.size = undefined;
    this.#look();
    for (const node of this.#held.keys()) this.#sizes.observe(node);
    if (this.#selector)
      this.#changes.observe(this.#root, {
        subtree: true,
        childList: true,
        attributeFilter: [
          "data-part",
          "data-state",
          "data-vary",
          "data-surface",
          "data-box",
          "data-size",
          "data-dress",
          "data-pressed",
          "data-gloss",
          "data-press",
        ],
      });
  }

  /** What stands on the cards has other places now. */
  moved() {
    if (![...this.#held.values()].some(({ small }) => small.length > 0) || this.#frame) return;
    this.#frame = requestAnimationFrame(() => {
      this.#frame = 0;
      this.#dodge([...this.#held.keys()]);
    });
  }

  close() {
    cancelAnimationFrame(this.#frame);
    this.#changes.disconnect();
    this.#sizes.disconnect();
    this.#held.clear();
  }

  /** Finds the parts that are to be drawn, and draws those that mean something else now. */
  #look() {
    const found = new Set(this.#selector ? this.#root.querySelectorAll(this.#selector) : []);
    for (const node of this.#held.keys())
      if (!found.has(node)) {
        this.#sizes.unobserve(node);
        this.#held.delete(node);
        clear(node);
      }
    for (const node of found) {
      const [part, known] = [node.getAttribute("data-part") ?? "", this.#held.get(node)];
      if (known) {
        known.part = part;
        if (known.size) this.#paint(node, known, known.size);
        continue;
      }
      const card = node.closest(".card")?.getAttribute("data-card") ?? "";
      this.#held.set(node, {
        part,
        seed: seedOf(`${card} ${part} ${part === "card" ? "" : this.#held.size}`),
        small: [],
        nodes: 0,
      });
      this.#sizes.observe(node);
    }
  }

  #sized(entries: ResizeObserverEntry[]) {
    const now: Element[] = [];
    for (const { target, borderBoxSize } of entries) {
      const held = this.#held.get(target);
      const [{ inlineSize: width, blockSize: height }] = borderBoxSize;
      if (!held) continue;
      held.size = { width, height };
      this.#paint(target, held, held.size);
      now.push(target);
    }
    this.#dodge(now);
  }

  /** What its box is now, as the sheet would have it. */
  #boxOf(node: Element, part: string, look?: ShapedLook): { box: Box; key: string; hasOwnCorners: boolean } {
    const all = this.#boxes.get(part) ?? [];
    const now = all.flatMap(({ selector }, i) => (node.matches(selector) ? [i] : []));
    const own = (node.getAttribute("data-surface") ?? undefined) as Own["surface"];
    const chosen = part === "card" ? chosenOn((this.#outfit as Outfit).whole, look, own) : undefined;
    const boxes = now.map((i) => {
      const { box, key } = all[i];
      return chosen ? shapedBox(surfaced({ box }, own).box ?? {}, key, chosen) : box;
    });
    const box: Box = Object.assign({}, ...boxes);
    // What somebody chose for this one, such as the island: see over/island/look.ts.
    const given = node.getAttribute("data-box");
    if (given) Object.assign(box, JSON.parse(given));
    const key = `${now} ${own} ${given} ${JSON.stringify(chosen)}`;
    return { box, key, hasOwnCorners: chosen?.corners !== undefined };
  }

  #paint(node: Element, held: Held, size: Size) {
    const outfit = this.#outfit as Outfit;
    const { part, seed } = held;
    const state = node.getAttribute("data-state") ?? "normal";
    const { cards, inside, page } = this.#all;
    const card = cards.get(node.closest(".card")?.getAttribute("data-card") ?? "");
    const isCard = part === "card";
    const look = card?.look ?? cards.get(node.getAttribute("data-rail") ?? "")?.look;
    const { box, key: of, hasOwnCorners } = this.#boxOf(node, part, look);
    const free = isCard ? card?.free : part === "screen" ? inside : undefined;
    const own = isCard && card?.palette ? node.getAttribute("data-dress") : "";
    const about = box.decor ? JSON.stringify([card?.name, free, page]) : "";
    const key = `${outfit.id} ${part} ${of} ${state} ${size.width}x${size.height} ${own} ${about} ${part === "tile" && node.matches(SHINING)}`;
    if (held.key === key) return;
    held.key = key;
    [held.small, held.nodes] = [[], 0];
    const hasFrame = isCard && !node.hasAttribute("data-surface") && !look?.isCapsule;
    const frame = hasFrame ? attempt(part, () => this.#frameOf(state, own ?? "", card?.palette)) : undefined;
    const under = isDressed(box) || frame ? size.width > 0 && size.height > 0 && underOf(node) : undefined;
    const hasShine = node.matches(SHINING);
    if (!under) {
      if (part === "tile") cut(node as HTMLElement, undefined, "--tile");
      return clear(node);
    }
    const { whole, families, pictures, kit } = outfit;
    const dressing = {
      palette: whole.palette,
      pictures,
      families,
      kit,
      seed,
      name: card?.name ?? "",
      now: state.split(" "),
      isClear: isCard ? outOf(size, free) : part === "screen" ? within(size, inside) : () => true,
    };
    const parts: Element[] = [];
    const drawn =
      isDrawn(box) &&
      attempt(part, () =>
        surface(box, size, { ...dressing, isCard: isCard || (!NO_CARD.has(part) && node.hasAttribute("data-box")) }),
      );
    if (drawn) parts.push(drawn);
    node.toggleAttribute("data-drawn", parts.length > 0);
    if (PICTURED.has(part)) cut(node as HTMLElement, drawn ? { box, size, seed } : undefined);
    if (part === "tile")
      cut(node as HTMLElement, drawn && hasShine ? { box: { ...box, pad: 0 }, size, seed } : undefined, "--tile");
    // For a picture behind all of a card.
    if (isCard) cut(node as HTMLElement, drawn ? { box: { ...box, pad: 0 }, size, seed } : undefined, "--outline");
    // One that can't be drawn takes none of the others along.
    const small = (box.decor ?? []).flatMap((one) => {
      const room = MOST_NODES - [...this.#held.values()].reduce((sum, { nodes }) => sum + nodes, 0);
      const found = attempt(part, () => ornament(one, size, { ...dressing, room }));
      held.nodes += found?.nodes ?? 0;
      return found ?? [];
    });
    if (small.length > 0) {
      // With other corners than the theme has, what it puts there ends where the card does.
      const isEnding = (isCut: boolean) => isCut || hasOwnCorners;
      const corners = small.some(({ isCut }) => isEnding(isCut)) && cornersOf(box);
      const edge = corners ? outline(size, corners, { hand: Number(box.hand ?? 0), seed }) : undefined;
      // One by one, so that each still lies on those before it.
      const lies = small.map(({ node, isCut }) =>
        isEnding(isCut) && edge ? made("ornaments", { "clip-path": `path("${edge}")` }, node) : node,
      );
      parts.push(made("ornaments", {}, ...lies));
    }
    if (frame) parts.push(frame);
    if (isCard)
      held.small = small
        .filter(({ place, isKept }) => !isKept && place.width * place.height < size.width * size.height * SMALL)
        .map(({ node, place }) => [node, place]);
    under.box.replaceChildren(...parts);
  }

  /** The theme's drawing for a card, cut in nine: its corners keep their shape. */
  #frameOf(state: string, own: string, palette?: Palette): HTMLElement | undefined {
    const { whole, kit } = this.#outfit as Outfit;
    const drawing = kit.own("card");
    if (!drawing?.frame) return undefined;
    const { slice, out, isRepeated } = drawing.frame;
    const loud = ["danger", "warning"].find((one) => state.split(" ").includes(one));
    const key = `${loud} ${own}`;
    const colors = palette ?? whole.palette;
    const picture = this.#frames.get(key) ?? asPicture(drawing, colors, [loud ?? "normal"], { level: loud ?? "line" });
    this.#frames.set(key, picture);
    return made("frame", {
      inset: `${-out}px`,
      "border-image-source": picture,
      "border-image-slice": slice.join(" "),
      "border-image-width": slice.map((one) => `${one}px`).join(" "),
      "border-image-repeat": isRepeated ? "round" : "stretch",
    });
  }

  /** The content comes first: a small thing on a card that something stands on isn't shown. */
  #dodge(nodes: Element[]) {
    const all = nodes.flatMap((node) => {
      const small = this.#held.get(node)?.small ?? [];
      return small.length > 0 ? [{ small, taken: taken(node as HTMLElement) }] : [];
    });
    for (const { small, taken } of all)
      for (const [node, { left, right, top, bottom }] of small) {
        const isOn = (one: DOMRect) =>
          Math.min(right, one.right) - Math.max(left, one.left) > 0 &&
          Math.min(bottom, one.bottom) - Math.max(top, one.top) > 0;
        node.toggleAttribute("data-hidden", taken.some(isOn));
      }
  }
}

/** Parts with a box of their own that are as solid as they are, whatever the card is. */
const NO_CARD = new Set(["tab", "tile"]);
/** Parts with a picture on them, which has the shape of the box. */
const PICTURED = new Set(["cover", "avatar"]);
/** Has what is on it end where its own outline does, as far in as it keeps free. */
function cut(node: HTMLElement, drawn: { box: Box; size: Size; seed: number } | undefined, name = "--clip") {
  const corners = drawn && cornersOf(drawn.box);
  if (!drawn || !corners) return node.style.removeProperty(name);
  const { box, size, seed } = drawn;
  const pad = Math.max(...[box.pad ?? 0].flat().map(Number), 0);
  const path = outline(size, corners, { inset: pad, hand: Number(box.hand ?? 0), seed, from: [-pad, -pad] });
  node.style.setProperty(name, `path("${path}")`);
}

const failed = new Set<string>();
/** What it gives, or nothing when it can't be drawn: that is said once, and everything else goes on. */
function attempt<T>(part: string, draw: () => T): T | undefined {
  try {
    return draw();
  } catch (error) {
    const line = `Something on the ${part} can't be drawn: ${error}`;
    if (!failed.has(line) && failed.size < 100) console.info(line);
    failed.add(line);
    return undefined;
  }
}

type IsClear = Dressing["isClear"];
/** Letters may reach out of a card as far as nothing else is there. */
const outOf =
  ({ width, height }: Size, free: Free = NOBODY.inside): IsClear =>
  ({ left, top, right, bottom }) =>
    left >= -free.left && top >= -free.top && right <= width + free.right && bottom <= height + free.bottom;
/** On the page they have to be where no card is, all of them. */
const within =
  ({ width, height }: Size, free: Free): IsClear =>
  ({ left, top, right, bottom }) =>
    left >= 0 &&
    top >= 0 &&
    right <= width &&
    bottom <= height &&
    (right <= free.left || bottom <= free.top || left >= width - free.right || top >= height - free.bottom);

function clear(node: Element) {
  node.removeAttribute("data-drawn");
  const under = hasUnder(node);
  if (under?.box.firstChild) under.box.replaceChildren();
}

const letters = document.createRange();
/** The places something stands in on a card, from its top left. What stands on a rail are its keys, and widgets that lie beside it on the page. */
function taken(card: HTMLElement): DOMRect[] {
  const { left, top, width: across } = card.getBoundingClientRect();
  // The page can be drawn smaller than it is.
  const zoom = card.offsetWidth / across || 1;
  // What is filled is something as a whole. Of other texts it is the letters, also of a title with a line below it.
  const isFilled = (one: Element) =>
    one.hasAttribute("data-drawn") || !/, 0\)$|transparent/.test(getComputedStyle(one).backgroundColor);
  const isRail = card.matches(".rail");
  const on = isRail ? [...(card.parentElement?.querySelectorAll(".card[data-on-rail]") ?? [])] : [card];
  const every = (selector: string) => on.flatMap((one) => [...one.querySelectorAll(selector)]);
  const texts = every(".body .text").map((text) => {
    if (isFilled(text)) return text.getBoundingClientRect();
    letters.selectNodeContents(text);
    const [all, seen] = [letters.getBoundingClientRect(), text.getBoundingClientRect()];
    return new DOMRect(all.left, all.top, Math.min(all.width, seen.width), all.height);
  });
  const headings = every(".body .heading").filter(isFilled);
  const others = [...headings, ...every(`.body :is(${CONTENT})`), ...(isRail ? card.querySelectorAll(".key") : [])].map(
    (one) => one.getBoundingClientRect(),
  );
  return [...texts, ...others]
    .filter(({ width, height }) => width > 0 && height > 0)
    .map((one) => new DOMRect((one.left - left) * zoom, (one.top - top) * zoom, one.width * zoom, one.height * zoom));
}

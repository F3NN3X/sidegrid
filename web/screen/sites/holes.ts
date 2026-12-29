// The holes in our page through which the sites behind it are seen: a mask on everything that lies below the place of a site. What lies over
// it, such as an alert or the island, has none. A mask changes nothing of what a finger is on, so the page still has every touch first.
import { under } from "../under.ts";

const FULL = "linear-gradient(#000 0 0)";
/** What of a display's page is under its cards, and the drawings of effects over them: none of those is drawn over a site. */
const LAYERS = ".back, .frame, .effects > *";
/** On the page's root and on the stage: what is behind them shows where nothing is drawn (screen.css, theme/sheet.ts). */
const OPEN = "data-holes";

type Box = Pick<DOMRect, "left" | "top" | "right" | "bottom" | "width" | "height">;

const px = (length: string) => Number.parseFloat(length) || 0;
const CORNERS = ["TopLeft", "TopRight", "BottomRight", "BottomLeft"] as const;

/** How round each corner of it is, in px. What lies in the corner of its card is as round as that leaves it. */
function cornersOf(node: Element, card?: Element) {
  const own = getComputedStyle(node);
  const box = node.getBoundingClientRect();
  const [on, style] = card ? [card.getBoundingClientRect(), getComputedStyle(card)] : [box, own];
  const far = {
    left: box.left - on.left,
    top: box.top - on.top,
    right: on.right - box.right,
    bottom: on.bottom - box.bottom,
  };
  const most = Math.min(box.width, box.height) / 2;
  return CORNERS.map((corner) => {
    const inside = Math.max(
      corner.startsWith("Top") ? far.top : far.bottom,
      corner.endsWith("Left") ? far.left : far.right,
    );
    const round = Math.max(px(own[`border${corner}Radius`]), px(style[`border${corner}Radius`]) - inside);
    return Math.max(0, Math.min(round, most));
  });
}

/** A box with round corners, as the path of a drawing. */
function path({ left, top, right, bottom }: Box, [a, b, c, d]: number[]) {
  const arc = (r: number, x: number, y: number) => (r > 0 ? `A${r} ${r} 0 0 1 ${x} ${y}` : "");
  return [
    `M${left + a} ${top}H${right - b}${arc(b, right, top + b)}`,
    `V${bottom - c}${arc(c, right - c, bottom)}`,
    `H${left + d}${arc(d, left, bottom - d)}`,
    `V${top + a}${arc(a, left + a, top)}Z`,
  ].join("");
}

const near = (box: Box, { left, top }: Box): Box => ({
  left: box.left - left,
  top: box.top - top,
  right: box.right - left,
  bottom: box.bottom - top,
  width: box.width,
  height: box.height,
});

interface Hole {
  box: DOMRect;
  /** What is cut out, as the address of a drawing. */
  drawing: string;
}

function holeOf(node: Element): Hole {
  const box = node.getBoundingClientRect();
  const card = node.closest(".card") ?? undefined;
  // What of the card itself lies over the site stays: the button for full screen, and what is said there.
  const beside = [...(node.parentElement?.children ?? [])].filter((one) => one !== node);
  const over = beside.filter((one) => one.getClientRects().length > 0 && getComputedStyle(one).visibility !== "hidden");
  const all = [
    path(near(box, box), cornersOf(node, card)),
    ...over.map((one) => path(near(one.getBoundingClientRect(), box), cornersOf(one))),
  ];
  const size = `width="${box.width}" height="${box.height}"`;
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" ${size}><path fill-rule="evenodd" d="${all.join("")}"/></svg>`;
  return { box, drawing: `url("data:image/svg+xml,${encodeURIComponent(svg)}")` };
}

const meets = (a: Box, b: Box) => a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom;

/** Whether this card lies under the site where the two meet. */
function isUnder(card: Element, node: Element, box: Box) {
  const own = card.getBoundingClientRect();
  if (!meets(own, box)) return false;
  const x = (Math.max(own.left, box.left) + Math.min(own.right, box.right)) / 2;
  const y = (Math.max(own.top, box.top) + Math.min(own.bottom, box.bottom)) / 2;
  const top = under({ x, y });
  return top !== undefined && !card.contains(top) && (top === node || card !== node.closest(".card"));
}

const RULES = ["mask-image", "mask-position", "mask-size", "mask-repeat", "mask-origin", "mask-clip", "mask-composite"];

export class Holes {
  /** What has a mask of ours, and which. */
  readonly #cut = new Map<HTMLElement, string>();
  #stage: Element | undefined;

  /** Has the page open where these are, and nowhere else. */
  show(open: Element[]) {
    if (open.length === 0 && this.#cut.size === 0) return;
    document.documentElement.toggleAttribute(OPEN, open.length > 0);
    this.#stage ??= open[0]?.closest(".stage") ?? undefined;
    this.#stage?.toggleAttribute(OPEN, open.length > 0);
    if (open.length === 0) this.#stage = undefined;
    const holes = open.map((node) => ({ node, ...holeOf(node) }));
    const wanted = new Map<HTMLElement, Hole[]>();
    const cut = (one: HTMLElement, hole: Hole) => wanted.set(one, [...(wanted.get(one) ?? []), hole]);
    for (const hole of holes) {
      const root = hole.node.getRootNode() as ShadowRoot;
      for (const layer of root.querySelectorAll<HTMLElement>(LAYERS)) cut(layer, hole);
      const card = hole.node.closest(".card");
      for (const one of root.querySelectorAll<HTMLElement>(".card"))
        if (one === card || isUnder(one, hole.node, hole.box)) cut(one, hole);
    }
    for (const one of [...this.#cut.keys()]) {
      if (wanted.has(one)) continue;
      for (const rule of RULES) one.style.removeProperty(rule);
      this.#cut.delete(one);
    }
    for (const [one, all] of wanted) this.#mask(one, all);
  }

  #mask(one: HTMLElement, holes: Hole[]) {
    const box = one.getBoundingClientRect();
    // From the inside of its border: that is where a mask counts from here.
    const at = holes.map((hole) => `${hole.box.left - box.left}px ${hole.box.top - box.top}px`);
    const size = holes.map((hole) => `${hole.box.width}px ${hole.box.height}px`);
    const own = [
      [...holes.map(({ drawing }) => drawing), FULL].join(", "),
      [...at, "0 0"].join(", "),
      [...size, "auto"].join(", "),
      [...holes.map(() => "no-repeat"), "repeat"].join(", "),
      "border-box",
      // What it draws outside of itself, such as its shadow, stays.
      "no-clip",
      "exclude",
    ];
    const said = own.join("|");
    if (this.#cut.get(one) === said) return;
    this.#cut.set(one, said);
    RULES.forEach((rule, i) => {
      one.style.setProperty(rule, own[i]);
    });
  }
}

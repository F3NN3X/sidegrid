// Looks at a card as a person would, and says what is wrong with it. It knows nothing of how the size was found: it only sees where things
// are and how they are painted.

/** The least that can be read, and the least a drawing is worth looking at, in px. */
const [TEXT, GAUGE, GRAPH] = [11, 44, 22];
/** The least contrast of text, and of what is off or that nobody knows: a theme makes that quieter (see theme/colors.ts). */
const [CONTRAST, QUIET] = [4.5, 3];
/** Lying on each other by less than this, in px or as a part of the taller one, is how letters are made. */
const [CLOSE, TALL] = [3, 0.13];

export interface Problem {
  /** What has gone because there was no room is nothing wrong in itself. */
  what:
    | "too small"
    | "sticks out"
    | "clipped"
    | "cut"
    | "hard to read"
    | "on top of each other"
    | "dropped"
    // Of the theme and no card: what of it is wrong, and what is drawn in a plain way for now.
    | "theme"
    | "plain"
    // Only for the command: an element with an empty place or a card that says why it can't be drawn, what became of an effect, and a
    // drawing that takes long.
    | "not drawn"
    | "no icon"
    | "effect"
    | "slow"
    // A picture or a drawing that never came.
    | "not there"
    // Nothing wrong: which layout of its widget a card has.
    | "layout";
  /** Of what was dropped: which element it is, and its number. */
  of: string;
  /** Of a text that was cut: how much of it can be seen, from 0 to 1. */
  seen?: number;
}

export const isSeen = (node: Element) => node.checkVisibility({ visibilityProperty: true });

/** The texts there are to see, each with the place its letters have. */
function textsIn(card: Element): { node: HTMLElement; text: string; box: DOMRect }[] {
  const walker = document.createTreeWalker(card, NodeFilter.SHOW_TEXT);
  const found = [];
  const range = document.createRange();
  while (walker.nextNode()) {
    const { parentElement: node, nodeValue } = walker.currentNode as Text;
    if (!node || !nodeValue?.trim() || !isSeen(node)) continue;
    range.selectNodeContents(walker.currentNode);
    found.push({ node, text: nodeValue.trim(), box: range.getBoundingClientRect() });
  }
  return found;
}

/** Whether a box round it hides a part of it for good. What a finger scrolls to isn't hidden. */
function clips({ left, right, top, bottom }: DOMRect, node: Element, card: Element): boolean {
  // The line of a text is taller than its letters.
  const line = Number.parseFloat(getComputedStyle(node).fontSize) * 0.25;
  for (let at = node.parentElement; at && at !== card; at = at.parentElement) {
    const { overflow, overflowY } = getComputedStyle(at);
    if (overflow === "visible") continue;
    const room = at.getBoundingClientRect();
    if (left < room.left - 2 || right > room.right + 2) return true;
    // Scrolled to, it is in this box, when that is as high as it. The ones round that have to show all of the box.
    if (overflowY === "auto" || overflowY === "scroll") {
      if (bottom - top > room.height + line) return true;
      [top, bottom] = [room.top, room.bottom];
    } else if (top < room.top - line || bottom > room.bottom + line) return true;
  }
  return false;
}

/** The part of it that can be seen: a text that was cut has a place for all of its letters. */
function seenOf({ node, box }: { node: Element; box: DOMRect }, card: Element): DOMRect {
  let { left, right, top, bottom } = box;
  for (let at: Element | null = node; at && at !== card; at = at.parentElement) {
    if (getComputedStyle(at).overflow === "visible") continue;
    const room = at.getBoundingClientRect();
    [left, right] = [Math.max(left, room.left), Math.min(right, room.right)];
    [top, bottom] = [Math.max(top, room.top), Math.min(bottom, room.bottom)];
  }
  return new DOMRect(left, top, Math.max(right - left, 0), Math.max(bottom - top, 0));
}

type Color = [red: number, green: number, blue: number, solid: number];
const canvas = new OffscreenCanvas(1, 1).getContext("2d", { willReadFrequently: true });

/** Any colour CSS knows, as the browser paints it. */
function painted(color: string): Color {
  if (!canvas) return [0, 0, 0, 0];
  canvas.clearRect(0, 0, 1, 1);
  canvas.fillStyle = color;
  canvas.fillRect(0, 0, 1, 1);
  const [red, green, blue, solid] = canvas.getImageData(0, 0, 1, 1).data;
  return [red, green, blue, solid / 255];
}

const over = (top: Color, under: Color): Color => {
  const at = (i: 0 | 1 | 2) => top[i] * top[3] + under[i] * (1 - top[3]);
  return [at(0), at(1), at(2), 1];
};
/** The colours of a gradient, each as the browser writes it. A pattern is too thin to count. */
const colorsIn = (image: string) =>
  image.startsWith("linear-gradient") || image.startsWith("radial-gradient(") ? (image.match(COLOR) ?? []) : [];
const COLOR = /(?:rgba?|color|color-mix)\((?:[^()]|\([^()]*\))*\)/g;
/** The pictures of a background, the top one first. */
const imagesOf = (all: string) => all.split(/, (?=[a-z-]*gradient\()/);

/** What a node is filled with: with a shape that is drawn, that is drawn too. */
const filledBy = (node: Element) =>
  (node.hasAttribute("data-drawn") ? node.shadowRoot?.querySelector(".surface > .fill") : undefined) ?? node;

/** Its letters are what is filled, and not the box round them. */
const isInLetters = (node: Element) => getComputedStyle(node).backgroundClip === "text";

/** What it lies on: a widget on the rail has no surface of its own, and isn't in that of the rail. */
function underOf(node: Element): Element | null {
  if (!node.matches("[data-on-rail]")) return node.parentElement;
  const { left, top, width, height } = node.getBoundingClientRect();
  const [x, y] = [left + width / 2, top + height / 2];
  const rails = [...(node.closest(".stage")?.querySelectorAll(".rail") ?? [])];
  const isOn = (rail: Element) => {
    const box = rail.getBoundingClientRect();
    return x > box.left && x < box.right && y > box.top && y < box.bottom;
  };
  return rails.find(isOn) ?? node.parentElement;
}

/** The colours of what a node is filled with, on each of these. */
function filled(node: Element, under: Color[]): Color[] {
  const { backgroundColor, backgroundImage, backgroundSize } = getComputedStyle(node);
  const own = painted(backgroundColor);
  let now = own[3] >= 0.999 ? [own] : under.map((one) => over(own, one));
  const sizes = backgroundSize.split(", ");
  const layers = imagesOf(backgroundImage).map((image, i) =>
    sizes[i % sizes.length] === "auto" ? colorsIn(image).map(painted) : [],
  );
  for (const colors of layers.toReversed())
    if (colors.length > 0) now = now.flatMap((one) => colors.map((color) => over(color, one)));
  return now;
}

/** The colours there are behind it: several where it stands on a gradient. */
function behind(node: Element): Color[] {
  const next = underOf(node);
  const under = next ? behind(next) : [BLACK];
  return isInLetters(node) ? under : filled(filledBy(node), under);
}
const BLACK: Color = [0, 0, 0, 1];
function light([red, green, blue]: Color): number {
  const [r, g, b] = [red, green, blue].map((part) => {
    const value = part / 255;
    return value <= 0.03928 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}
/** The part whose letters it is written in, when those are filled with a gradient. */
function lettersOf(node: Element): Element | undefined {
  for (let at: Element | null = node; at && !at.matches(".card"); at = at.parentElement) if (isInLetters(at)) return at;
  return undefined;
}
function contrast(node: Element): number {
  const color = painted(getComputedStyle(node).color);
  // Through letters without a colour of their own their gradient is seen: where that is read the worst is what counts.
  const letters = color[3] < 0.01 ? lettersOf(node) : undefined;
  const all = behind(node).flatMap((back) =>
    (letters ? filled(letters, [back]) : [over(color, back)]).map((ink) => {
      const [a, b] = [light(ink), light(back)];
      return (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
    }),
  );
  return Math.min(...all);
}

/** How far in from its right edge a text ends in dots: a chip has some room beside its letters. */
const inside = (line: Element) => Number.parseFloat(getComputedStyle(line).paddingRight) || 0;

/** Whether all of a text can be seen. */
function lookForAll({ node, text, box }: ReturnType<typeof textsIn>[number], card: Element): Problem[] {
  const line = node.closest(".text");
  const room = line?.getBoundingClientRect();
  const isLines = line?.matches("[data-lines]");
  // Letters can reach a pixel or two below their line, as fit/measure.ts allows: that cuts nothing.
  const isOver = line && line.scrollHeight > line.clientHeight + 2;
  const seen =
    !line || !room
      ? 1
      : isLines
        ? isOver
          ? line.clientHeight / line.scrollHeight
          : 1
        : (room.right - inside(line) - box.left) / box.width;
  // A block of a timeline has the room its time gives it, so the name beside its time ends where the block does.
  const isName = line?.matches(".timeline .span .row > .text + .text");
  if (seen < 0.998) return isName ? [] : [{ what: "cut", of: text, seen }];
  return clips(box, node, card) ? [{ what: "clipped", of: text }] : [];
}

function lookAtText({ node, text }: ReturnType<typeof textsIn>[number]): Problem[] {
  const said: Problem[] = [];
  const style = getComputedStyle(node);
  if (Number.parseFloat(style.fontSize) < TEXT) said.push({ what: "hard to read", of: `${text}: ${style.fontSize}` });
  const has = contrast(node);
  const least = node.closest('[data-state="off"], [data-state="missing"], [data-role="dim"]') ? QUIET : CONTRAST;
  if (has < least) said.push({ what: "hard to read", of: `${text}: contrast ${has.toFixed(1)}` });
  return said;
}

function lookAtDrawings(card: Element): Problem[] {
  const said: Problem[] = [];
  const least: [string, number, "width" | "height"][] = [
    [".gauge", GAUGE, "height"],
    [".gauge", GAUGE, "width"],
    [".plot", GRAPH, "height"],
    [".plot", GRAPH, "width"],
    [".meter[data-upright]", GRAPH, "height"],
    [".spectrum:not([data-size])", GRAPH, "height"],
    [".fader > .slide", GAUGE, "height"],
    [".rings", GAUGE, "width"],
    [".rings", GAUGE, "height"],
    [".clock", GAUGE, "width"],
    [".clock", GAUGE, "height"],
    [".compass", GAUGE, "width"],
    [".compass", GAUGE, "height"],
    [".sunpath", GRAPH, "height"],
    [".timeline > .field", GRAPH, "height"],
  ];
  for (const [selector, size, side] of least)
    for (const node of card.querySelectorAll(selector)) {
      const has = node.getBoundingClientRect()[side];
      if (isSeen(node) && has < size)
        said.push({
          what: "hard to read",
          of: `${wordOf(node.classList.contains("plot") ? (node.closest(".trend") ?? node) : node)}: ${has.toFixed(0)} px ${side === "width" ? "wide" : "high"}`,
        });
    }
  return said;
}

/** What the format calls an element. A chart is drawn as a trend is, and a range as a bar. */
const wordOf = ({ classList }: Element) =>
  ["chart", "range"].find((word) => classList.contains(word)) ?? classList[0] ?? "part";

/** What was dropped, the highest number first. */
function goneFrom(card: Element): Problem[] {
  const all = [...card.querySelectorAll("[data-dropped]")].map((node) => ({
    order: Number(node.getAttribute("data-drop")),
    of: wordOf(node),
  }));
  const said = all.sort((a, b) => b.order - a.order).map(({ order, of }) => `${of} ${order}`);
  return [...new Set(said)].map((of) => ({ what: "dropped", of }));
}

/** Whether it only says that it has no room; of a card whose details are in its place, whether those do. */
export const isTooSmall = (card: Element) =>
  (card.querySelector(".details") ?? card).querySelector("[data-too-small]") !== null;

/** Everything that is wrong with a card, and what it left out. */
export function look(card: Element): Problem[] {
  const own = card.getBoundingClientRect();
  if (isTooSmall(card)) return [{ what: "too small", of: `${own.width} x ${own.height}` }];
  const texts = textsIn(card);
  return [...goneFrom(card), ...lookAtDrawings(card), ...placed(card, texts), ...texts.flatMap(lookAtText)];
}

/** What of the keys of a rail is hard to read, and what isn't whole. */
export const lookAtRail = (rail: Element): Problem[] =>
  textsIn(rail).flatMap((text) => {
    const { scrollWidth, clientWidth } = text.node;
    const seen = clientWidth / Math.max(scrollWidth, 1);
    return [...lookAtText(text), ...(seen < 0.998 ? [{ what: "cut" as const, of: text.text, seen }] : [])];
  });

/** What of a card has no room where it is. */
export function placed(card: Element, texts = textsIn(card)): Problem[] {
  const own = card.getBoundingClientRect();
  const said: Problem[] = [];
  for (const node of card.querySelectorAll(".body *")) {
    if (!isSeen(node) || node.closest("svg, [data-part=bar], .heat") !== null) continue;
    // Only what can be seen of it: the box of a letter is taller than the letter, and a number hides that.
    const { left, right, top, bottom, width, height } = seenOf({ node, box: node.getBoundingClientRect() }, card);
    const isOut = left < own.left - 1 || right > own.right + 1 || top < own.top - 1 || bottom > own.bottom + 1;
    if (width > 0 && height > 0 && isOut)
      said.push({ what: "sticks out", of: `${node.className} ${node.textContent?.slice(0, 30)}` });
  }
  for (const text of texts) said.push(...lookForAll(text, card));
  const parts = texts.map((text) => ({
    text: text.text,
    box: seenOf(text, card),
    // A filled field has its number twice, and what is filled hides the one under it.
    on: text.node.closest(".fader > .slide > .track"),
  }));
  parts.forEach((a, i) => {
    for (const b of parts.slice(i + 1)) {
      if (a.on && a.on === b.on) continue;
      const [across, down] = [
        Math.min(a.box.right, b.box.right) - Math.max(a.box.left, b.box.left),
        Math.min(a.box.bottom, b.box.bottom) - Math.max(a.box.top, b.box.top),
      ];
      const least = Math.max(CLOSE * 2, TALL * Math.max(a.box.height, b.box.height));
      if (across > CLOSE && down > least) said.push({ what: "on top of each other", of: `${a.text} / ${b.text}` });
    }
  });
  return said;
}

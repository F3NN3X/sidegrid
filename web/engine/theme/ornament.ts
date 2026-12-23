// Small things a theme puts on a box: a strip, a corner piece, a few words, one of its drawings.
import type { Ornament } from "../../formats/types";
import type { Painting } from "./box";
import { copyOf } from "./drawing";
import type { Kit } from "./kit";
import { paint, within } from "./paint";
import type { Size } from "./shape";
import { node, surface } from "./surface";
import { type Families, familyOf } from "./text";

export interface Dressing extends Painting {
  seed: number;
  families: Families;
  kit: Kit;
  /** The name of the card it is on. */
  name: string;
  /** What the box means now, for a drawing that shows it. */
  now: string[];
  /** Whether something in this place on it is seen whole. */
  isClear: (place: DOMRect) => boolean;
  /** How many more nodes there may be. */
  room: number;
}

/** Farther out than this nothing is put, in px. */
const FAR = 2000;
/** The least words are written in, in px. */
const LEAST = 11;

interface Placed {
  node: HTMLElement;
  place: DOMRect;
  /** How many nodes its drawing has. */
  nodes: number;
  /** It ends where the box does. */
  isCut: boolean;
  /** It stays where something stands on it. */
  isKept: boolean;
}

/** 12, "50%" or "100%-20", of a side this long. */
function long(given: number | string | undefined, side: number): number | undefined {
  if (typeof given !== "string") return within(given, 0, 2 * FAR);
  const [, share, less] = /^(\d+(?:\.\d+)?)%(?:\s*-\s*(\d+(?:\.\d+)?))?$/.exec(given) ?? [];
  return share === undefined ? undefined : within((Number(share) / 100) * side - Number(less ?? 0), 0, 2 * FAR);
}

const ACROSS: Record<string, "l" | "c" | "r"> = {
  tl: "l",
  l: "l",
  bl: "l",
  t: "c",
  c: "c",
  b: "c",
  tr: "r",
  r: "r",
  br: "r",
};
const DOWN: Record<string, "t" | "c" | "b"> = {
  tl: "t",
  t: "t",
  tr: "t",
  l: "c",
  c: "c",
  r: "c",
  bl: "b",
  b: "b",
  br: "b",
};

function wordsOf({ text, font, size, color, spacing }: Ornament, { palette, families, name }: Dressing): HTMLElement[] {
  if (typeof text !== "string" || text === "") return [];
  const made = node("words");
  made.textContent = text.replaceAll("{widget}", name);
  const family = familyOf(typeof font === "string" ? font : "body", families);
  if (family) made.style.setProperty("font-family", family);
  made.style.setProperty("font-size", `${Math.max(within(size, 4, 200) ?? LEAST, LEAST)}px`);
  made.style.setProperty("color", paint(color ?? "label", "own", palette) ?? "var(--own-label)");
  const wide = within(spacing, -0.2, 2);
  if (wide) made.style.setProperty("letter-spacing", `${wide}em`);
  return [made];
}

/** About how wide a letter is, against its size. */
const LETTER = 0.6;

/** Where the letters of an ornament are: in the middle of it when it has a size. */
function lettersIn(place: DOMRect, text: string, { w, h, spacing }: Ornament, size: number, degrees: number): DOMRect {
  const long = text.length * size * (LETTER + (within(spacing, -0.2, 2) ?? 0));
  const [sin, cos] = [degrees, degrees + 90].map((one) => Math.abs(Math.sin((one * Math.PI) / 180)));
  const [wide, high] = [long * cos + size * sin, long * sin + size * cos];
  // Without one they begin where it does.
  const isAtStart = (given: unknown) => given === undefined && degrees === 0;
  const left = isAtStart(w) ? place.left : place.left + (place.width - wide) / 2;
  const top = isAtStart(h) ? place.top : place.top + (place.height - high) / 2;
  return new DOMRect(left, top, wide, high);
}

/** One of them on a box of this size, with its place there, or nothing when there is no room for it. */
export function ornament(given: Ornament, box: Size, dressing: Dressing): Placed | undefined {
  const { at, min, drawing, fill, line, corners, box: own } = given;
  const [across, down] = [ACROSS[at], DOWN[at]];
  if (!across || !down) return undefined;
  if (min && (box.width < Number(min[0]) || box.height < Number(min[1]))) return undefined;
  const drawn = typeof drawing === "string" ? dressing.kit.own(drawing) : undefined;
  // A drawing has a size of its own, for one that isn't given any.
  const [width, height] = [long(given.w, box.width) ?? drawn?.width, long(given.h, box.height) ?? drawn?.height];
  const [x, y] = [within(given.x ?? 0, -FAR, FAR) ?? 0, within(given.y ?? 0, -FAR, FAR) ?? 0];
  const degrees = within(given.turn, -360, 360);
  const letter = Math.max(within(given.size, 4, 200) ?? LEAST, LEAST);
  const [words] = wordsOf(given, dressing);
  const text = words?.textContent ?? "";
  const [wide, high] = [width ?? text.length * letter * LETTER, height ?? letter];
  const from = (side: "l" | "c" | "r" | "t" | "b", by: number, all: number, own: number) =>
    side === "c" ? (all - own) / 2 + by : side === "l" || side === "t" ? by : all - own - by;
  const place = new DOMRect(from(across, x, box.width, wide), from(down, y, box.height, high), wide, high);
  // Words that something lies on, or that end at the edge of the page, are no words, and what they stood on says nothing then.
  if (words && !dressing.isClear(lettersIn(place, text, given, letter, degrees ?? 0))) return undefined;
  const made = node("ornament");
  const put = (name: string, value: string) => made.style.setProperty(name, value);
  if (across === "c") put("left", `calc(50% + ${x}px)`);
  else put(across === "l" ? "left" : "right", `${x}px`);
  if (down === "c") put("top", `calc(50% + ${y}px)`);
  else put(down === "t" ? "top" : "bottom", `${y}px`);
  if (width !== undefined) put("width", `${width}px`);
  if (height !== undefined) put("height", `${height}px`);
  const middle =
    across === "c" || down === "c" ? `translate(${across === "c" ? "-50%" : "0"}, ${down === "c" ? "-50%" : "0"})` : "";
  const moves = [middle, degrees ? `rotate(${degrees}deg)` : ""].filter(Boolean).join(" ");
  if (moves) put("transform", moves);
  const alpha = within(given.alpha, 0, 1);
  if (alpha !== undefined) put("opacity", String(alpha));
  if (width !== undefined && height !== undefined) {
    const size = { width, height };
    made.setAttribute("data-sized", "");
    if (own) made.append(surface(own, size, dressing));
    if (fill || line) made.append(surface({ fill: fill ?? null, line: line ?? null, corners }, size, dressing));
  }
  const nodes = drawn && drawn.nodes <= dressing.room ? drawn.nodes : 0;
  if (drawn && nodes > 0) {
    const copy = copyOf(drawn);
    copy.setAttribute("data-now", dressing.now.join(" ") || "normal");
    copy.style.setProperty("--share", "1");
    made.append(copy);
  }
  if (words) made.insertBefore(words, nodes > 0 ? made.lastChild : null);
  if (made.childElementCount === 0) return undefined;
  return { node: made, place, nodes, isCut: given.clip === true, isKept: given.keep === true };
}

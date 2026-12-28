// How one tile differs from those of the theme: the line round it, its corners, a shine over it, and what a finger on it looks like. As a
// box of the format, so that a theme that draws its tiles itself has it too: see painter.ts.
import type { Box, TileLook } from "../../../formats/types";
import type { Scope } from "../../scope";
import { boxRules, isDrawn, type Rules, styled } from "../../theme/box";
import { rounded } from "../../theme/look";
import { within } from "../../theme/paint";
import { cornersOf } from "../../theme/shape";
import type { Outfit } from "../../theme/wardrobe";
import type { Look } from "../../values/readers";
import { mark } from "../../write";
import { wordOf } from "../sound/given";

/** The line and the room inside it, in px. */
const FRAMES = { none: { line: 0, pad: 0 }, thin: { line: 1, pad: 4 }, thick: { line: 3, pad: 8 } };
type Frame = keyof typeof FRAMES;
/** The largest corner there is, in px. */
const MOST = 60;

type Corners = number | "pill" | undefined;
/** What of its box is another than the theme's. `given` is the theme's. */
function boxOf(given: Box, frame: Frame | undefined, corners: Corners): Box {
  const box: Box = {};
  if (frame) {
    const { line, pad } = FRAMES[frame];
    box.line = line === 0 ? null : { color: "line", ...styled(given.line ?? null), sides: undefined, width: line };
    box.pad = pad;
  }
  if (corners !== undefined) box.corners = rounded(corners, given);
  return box;
}

/** The corners of a picture on it. Those that aren't round are none that CSS has. */
function innerOf(box: Box): string {
  const [{ kind, across, isShare }] = cornersOf(box) ?? [{ kind: "cut", across: 0, isShare: [false] }];
  if (kind !== "round" && kind !== "squircle") return "0px";
  return isShare[0] ? `${across * 100}%` : `${Math.max(across - Number([box.pad ?? 0].flat()[0]), 0)}px`;
}

const themes = ({ whole: { styles } }: Outfit, states: string[]): Box =>
  Object.assign({}, ...["tile", ...states.map((state) => `tile:${state}`)].map((key) => styles.get(key)?.box));

/** Has a tile look as its widget says. Gives whether what is on it has another place for it. */
export function tiling(node: HTMLElement, spec: TileLook, scope: Scope) {
  const readFrame = wordOf(scope, spec.frame, Object.keys(FRAMES) as Frame[]);
  const readGloss = wordOf(scope, spec.gloss, ["soft", "strong"]);
  const readPress = wordOf(scope, spec.press, ["dip", "glow", "none"]);
  const { corners } = spec;
  const raw = typeof corners === "string" && corners !== "pill" ? scope.raw(corners) : undefined;
  const readCorners = (look: Look): Corners => {
    const value = raw ? raw(look).value : corners;
    return value === "pill" ? value : within(value, 0, MOST);
  };
  let names: string[] = [];
  const put = (rules: Rules) => {
    for (const name of names) if (!Object.hasOwn(rules, name)) node.style.removeProperty(name);
    names = Object.keys(rules);
    for (const [name, rule] of Object.entries(rules)) node.style.setProperty(name, rule);
  };
  let last = "";
  return (look: Look, isTile: boolean, states: string[]): boolean => {
    const [frame, own, outfit] = [readFrame(look), readCorners(look), scope.worn(look)];
    mark(node, "data-gloss", isTile ? readGloss(look) : undefined);
    mark(node, "data-press", isTile ? readPress(look) : undefined);
    const given = outfit ? themes(outfit, states) : {};
    const box = isTile && outfit ? boxOf(given, frame, own) : {};
    const fields = Object.keys(box);
    const all = { ...given, ...box };
    const isOther = fields.length > 0;
    mark(node, "data-box", isOther ? JSON.stringify(box) : undefined);
    mark(node, "data-inner", isOther ? "" : undefined);
    if (outfit && isOther) {
      const { whole, pictures } = outfit;
      // What is drawn has its line and its corners from there.
      const inSheet = isDrawn(all) ? fields.filter((field) => field === "pad") : fields;
      put({ ...boxRules(all, inSheet, { palette: whole.palette, pictures }), "--inner": innerOf(all) });
    } else put({});
    const now = String(box.pad);
    const isMoved = last !== "" && last !== now;
    last = now;
    return isMoved;
  };
}

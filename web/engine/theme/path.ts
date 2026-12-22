// The shapes of a drawing as the pieces they are made of. Pure.

export type Point = [x: number, y: number];
/** a, b, c, d, e, f, as SVG has them. */
type Matrix = [number, number, number, number, number, number];
const SAME: Matrix = [1, 0, 0, 1, 0, 0];

const times = (a: Matrix, b: Matrix): Matrix => [
  a[0] * b[0] + a[2] * b[1],
  a[1] * b[0] + a[3] * b[1],
  a[0] * b[2] + a[2] * b[3],
  a[1] * b[2] + a[3] * b[3],
  a[0] * b[4] + a[2] * b[5] + a[4],
  a[1] * b[4] + a[3] * b[5] + a[5],
];
const put = ([a, b, c, d, e, f]: Matrix, [x, y]: Point): Point => [a * x + c * y + e, b * x + d * y + f];

const RADIANS = Math.PI / 180;
/** Numbers with white space or commas between them. */
export const numbers = (text: string | null | undefined): number[] =>
  (text ?? "")
    .split(/[\s,]+/)
    .filter(Boolean)
    .map(Number);

/** A transform list as one matrix. */
function matrix(text: string | null): Matrix {
  let total = SAME;
  for (const [, name, args] of (text ?? "").matchAll(/([a-zA-Z]+)\s*\(([^)]*)\)/g)) {
    const v = numbers(args);
    const [first = 0, second = 0, third = 0] = v;
    const [sin, cos] = [Math.sin(first * RADIANS), Math.cos(first * RADIANS)];
    const ways: Record<string, () => Matrix> = {
      matrix: () => [0, 1, 2, 3, 4, 5].map((i) => v[i] ?? 0) as Matrix,
      translate: () => [1, 0, 0, 1, first, second],
      scale: () => [first, 0, 0, v[1] ?? first, 0, 0],
      rotate: () =>
        times(times([1, 0, 0, 1, second, third], [cos, sin, -sin, cos, 0, 0]), [1, 0, 0, 1, -second, -third]),
      skewX: () => [1, 0, Math.tan(first * RADIANS), 1, 0, 0],
      skewY: () => [1, Math.tan(first * RADIANS), 0, 1, 0, 0],
    };
    if (Object.hasOwn(ways, name)) total = times(total, ways[name]());
  }
  return total;
}

/** A piece of a line, from where the one before it ends. `by` are what bends it: the points of a curve, or how an arc goes. */
interface Piece {
  kind: "line" | "cubic" | "quadratic" | "arc";
  from: Point;
  to: Point;
  by: Point[];
  arc?: { across: number; down: number; turn: number; isLarge: boolean; isSweeping: boolean };
  /** It is the first of a line of its own. */
  isFirst: boolean;
}

const COUNTS: Record<string, number> = { m: 2, l: 2, t: 2, h: 1, v: 1, c: 6, s: 4, q: 4, a: 7 };
const NUMBER = /[\s,]*([-+]?(?:\d+\.?\d*|\.\d+)(?:[eE][-+]?\d+)?)/y;
/** The two flags of an arc can stand against each other and what comes after them. */
const FLAG = /[\s,]*([01])/y;

/** The numbers after a command, in groups of as many as it takes. They are read one by one, since nothing has to stand between two. */
function groups(command: string, text: string): number[][] {
  const [all, count]: [number[][], number] = [[], COUNTS[command]];
  for (let at = 0; ; ) {
    const group: number[] = [];
    for (let i = 0; i < count; i++) {
      const way = command === "a" && (i === 3 || i === 4) ? FLAG : NUMBER;
      way.lastIndex = at;
      const found = way.exec(text);
      if (!found) return all;
      at = way.lastIndex;
      group.push(Number(found[1]));
    }
    all.push(group);
  }
}

const mirrored = ([x, y]: Point, about: Point): Point => [2 * about[0] - x, 2 * about[1] - y];

/** Path data as its pieces. */
export function piecesOf(data: string): Piece[] {
  const all: Piece[] = [];
  let [at, start, control, isFirst]: [Point, Point, Point | undefined, boolean] = [[0, 0], [0, 0], undefined, true];
  const add = (piece: Pick<Piece, "kind" | "to" | "by" | "arc">) => {
    all.push({ ...piece, from: at, isFirst });
    [at, isFirst] = [piece.to, false];
  };
  for (const [, command, rest] of data.matchAll(/([a-df-zA-DF-Z])([^a-df-zA-DF-Z]*)/g)) {
    const kind = command.toLowerCase();
    if (kind === "z") {
      add({ kind: "line", to: start, by: [] });
      [control, isFirst] = [undefined, true];
      continue;
    }
    if (!Object.hasOwn(COUNTS, kind)) return all;
    groups(kind, rest).forEach((v, i) => {
      const [x, y] = command === kind ? at : [0, 0];
      const point = (k: number): Point => [v[k] + x, v[k + 1] + y];
      if (kind === "m" && i === 0) {
        [at, control, isFirst] = [point(0), undefined, true];
        start = at;
        return;
      }
      const before = control ? mirrored(control, at) : at;
      control = undefined;
      if (kind === "h") add({ kind: "line", to: [v[0] + x, at[1]], by: [] });
      else if (kind === "v") add({ kind: "line", to: [at[0], v[0] + y], by: [] });
      else if (kind === "c" || kind === "s") {
        const by = kind === "c" ? [point(0), point(2)] : [before, point(0)];
        add({ kind: "cubic", to: point(kind === "c" ? 4 : 2), by });
        control = by[1];
      } else if (kind === "q" || kind === "t") {
        const by = kind === "q" ? point(0) : before;
        add({ kind: "quadratic", to: point(kind === "q" ? 2 : 0), by: [by] });
        control = by;
      } else if (kind === "a") {
        const [across, down] = [Math.abs(v[0]), Math.abs(v[1])];
        add({
          kind: "arc",
          to: point(5),
          by: [],
          arc: { across, down, turn: v[2], isLarge: v[3] === 1, isSweeping: v[4] === 1 },
        });
      } else add({ kind: "line", to: point(0), by: [] });
    });
  }
  return all;
}

/** Where an arc is after each of so many equal steps, as SVG says it goes. */
function alongArc({ from, to, arc }: Piece, count: number): Point[] {
  const { turn, isLarge, isSweeping } = arc as NonNullable<Piece["arc"]>;
  let { across, down } = arc as NonNullable<Piece["arc"]>;
  const back = matrix(`rotate(${-turn})`);
  const [x, y] = put(back, [(from[0] - to[0]) / 2, (from[1] - to[1]) / 2]);
  if (across === 0 || down === 0 || (x === 0 && y === 0)) return [to];
  const least = Math.sqrt((x / across) ** 2 + (y / down) ** 2);
  if (least > 1) [across, down] = [across * least, down * least];
  const under = (across * y) ** 2 + (down * x) ** 2;
  const far = Math.sqrt(Math.max((across * down) ** 2 / under - 1, 0)) * (isLarge === isSweeping ? -1 : 1);
  const middle: Point = [(far * across * y) / down, (-far * down * x) / across];
  const angle = (px: number, py: number) => Math.atan2((py - middle[1]) / down, (px - middle[0]) / across);
  const first = angle(x, y);
  let way = angle(-x, -y) - first;
  if (isSweeping && way < 0) way += 2 * Math.PI;
  if (!isSweeping && way > 0) way -= 2 * Math.PI;
  const on = matrix(`translate(${(from[0] + to[0]) / 2} ${(from[1] + to[1]) / 2}) rotate(${turn})`);
  return Array.from({ length: count }, (_, i) => {
    const at = first + (way * (i + 1)) / count;
    return put(on, [middle[0] + across * Math.cos(at), middle[1] + down * Math.sin(at)]);
  });
}

/** The points a piece goes through when it is made of so many straight ones. */
export function straight(piece: Piece, count: number): Point[] {
  const { kind, from, to, by } = piece;
  if (kind === "line") return [to];
  if (kind === "arc") return alongArc(piece, count);
  const mix = (a: Point, b: Point, at: number): Point => [a[0] + (b[0] - a[0]) * at, a[1] + (b[1] - a[1]) * at];
  return Array.from({ length: count }, (_, i) => {
    let all = [from, ...by, to];
    while (all.length > 1) all = all.slice(1).map((one, k) => mix(all[k], one, (i + 1) / count));
    return all[0];
  });
}

const ACROSS = new Set(["x", "width", "cx", "rx", "x1", "x2"]);
/** A length of a shape: a per cent is of the width for what lies across, of the height for what lies down, of their mean for a radius. */
function long(node: Element, name: string, [, , width, height]: number[]): number {
  const text = (node.getAttribute(name) ?? "").trim();
  const size = Number.parseFloat(text) || 0;
  if (!text.endsWith("%")) return size;
  return (size / 100) * (ACROSS.has(name) ? width : name === "r" ? Math.hypot(width, height) / Math.SQRT2 : height);
}

/** Both radii of an ellipse. One that isn't given is as long as the other. */
function radii(node: Element, view: number[]): [across: number, down: number] {
  if (node.localName === "circle") return [long(node, "r", view), long(node, "r", view)];
  const [across, down] = ["rx", "ry"].map((name) => node.hasAttribute(name) && long(node, name, view));
  return [across === false ? down || 0 : across, down === false ? across || 0 : down];
}

/** The same line as path data, or undefined for what is no shape. */
export function dataOf(node: Element, view: number[]): string | undefined {
  const n = (name: string) => long(node, name, view);
  switch (node.localName) {
    case "path":
      return node.getAttribute("d") ?? "";
    case "line":
      return `M${n("x1")} ${n("y1")}L${n("x2")} ${n("y2")}`;
    case "polyline":
    case "polygon": {
      const points = node.getAttribute("points") ?? "";
      return points.trim() === "" ? "" : `M${points}${node.localName === "polygon" ? "z" : ""}`;
    }
    case "circle":
    case "ellipse": {
      const [across, down] = radii(node, view);
      const arc = (by: number) => `a${across} ${down} 0 0 1 ${by} 0`;
      return `M${n("cx") - across} ${n("cy")}${arc(across * 2)}${arc(-across * 2)}`;
    }
    case "rect": {
      const [w, h] = [n("width"), n("height")];
      return `M${n("x")} ${n("y")}h${w}v${h}h${-w}z`;
    }
    default:
      return undefined;
  }
}

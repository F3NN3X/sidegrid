// The gradient of a line. CSS has one only for what is filled, so a line that has one is drawn, and its gradient stands in the drawing itself.
import type { Color, LineColor } from "../../formats/types";
import type { Palette } from "./colors";
import { type Form, paint, within } from "./paint";

type LineGradient = Exclude<LineColor, Color>;
export const isGradient = (color: unknown): color is LineGradient =>
  typeof color === "object" && color !== null && Array.isArray((color as LineGradient).gradient);

const colorOf = (stop: LineGradient["gradient"][number]) => (typeof stop === "string" ? stop : stop?.color);

/** The one colour of a line for where there is no gradient: its first. */
export const firstOf = (color: LineColor): Color => (isGradient(color) ? colorOf(color.gradient[0]) : (color as Color));

/** Each colour as CSS with its place from 0 to 1, as CSS deals them out where none is said. Undefined when one is no colour. */
export function stopsOf(
  { gradient }: LineGradient,
  form: Form,
  palette: Palette,
): [color: string, at: number][] | undefined {
  const colors = gradient.map((stop) => paint(colorOf(stop), form, palette));
  if (colors.length < 2 || colors.includes(undefined)) return undefined;
  const last = colors.length - 1;
  const said = gradient.map((stop, i) => {
    const at = typeof stop === "string" ? undefined : within(stop.at, 0, 100);
    return at ?? (i === 0 ? 0 : i === last ? 100 : undefined);
  });
  let before = 0;
  return colors.map((color, i) => {
    let at = said[i];
    if (at === undefined) {
      const next = said.findIndex((one, j) => j > i && one !== undefined);
      at = before + ((said[next] as number) - before) / (next - i + 1);
    }
    before = Math.max(before, at);
    return [color as string, before / 100];
  });
}

/** Where it begins and ends in a box of this size, as CSS has it. */
export function endsOf(
  { angle }: LineGradient,
  width: number,
  height: number,
): [x1: number, y1: number, x2: number, y2: number] {
  const turn = ((within(angle, -360, 360) ?? 180) * Math.PI) / 180;
  const [x, y] = [Math.sin(turn), -Math.cos(turn)];
  const half = (Math.abs(width * x) + Math.abs(height * y)) / 2;
  const [middle, center] = [width / 2, height / 2];
  return [middle - x * half, center - y * half, middle + x * half, center + y * half];
}

const SVG = "http://www.w3.org/2000/svg";
let last = 0;
interface Drawn {
  node: SVGElement;
  /** What refers to it. */
  url: string;
}

/** For a drawing whose px are those of this box. Undefined when it can't be drawn. */
export function gradientNode(
  color: LineGradient,
  { width, height }: { width: number; height: number },
  form: Form,
  palette: Palette,
): Drawn | undefined {
  const stops = stopsOf(color, form, palette);
  if (!stops) return undefined;
  const node = document.createElementNS(SVG, "linearGradient");
  node.id = `line${++last}`;
  node.setAttribute("gradientUnits", "userSpaceOnUse");
  const ends = endsOf(color, width, height);
  for (const [i, name] of ["x1", "y1", "x2", "y2"].entries()) node.setAttribute(name, ends[i].toFixed(2));
  for (const [color, at] of stops) {
    const stop = document.createElementNS(SVG, "stop");
    stop.setAttribute("offset", at.toFixed(4));
    stop.style.setProperty("stop-color", color);
    node.append(stop);
  }
  return { node, url: `url(#${node.id})` };
}

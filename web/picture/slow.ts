// Draws each drawing of a theme once by itself, and says which take long. The page can't end one that never comes to an end: the command
// ends the whole browser then, and knows from what was said last which drawing it was.
import type { Source } from "../engine/source";
import type { Palette } from "../engine/theme/colors";
import { asPicture, readDrawing } from "../engine/theme/drawing";
import { at } from "./given";
import type { Problem } from "./look";

/** Milliseconds that are too long for one, at this many px of its longer side. */
const [LONG, LARGE] = [50, 600];

/** Whatever it can ask for as a colour is one: only the shapes cost time. */
const colorsFor = (text: string): Palette =>
  Object.fromEntries([...(text.match(/[a-z][a-z0-9-]*/g) ?? []), "lit"].map((name) => [name, "#808080"]));

async function timeOf(address: string, width: number, height: number): Promise<number> {
  const image = new Image();
  image.src = address;
  await image.decode();
  const scale = LARGE / Math.max(width, height);
  const canvas = new OffscreenCanvas(Math.ceil(width * scale), Math.ceil(height * scale));
  const context = canvas.getContext("2d", { willReadFrequently: true });
  const from = performance.now();
  context?.drawImage(image, 0, 0, canvas.width, canvas.height);
  // Only now it has to be there.
  context?.getImageData(0, 0, 1, 1);
  return performance.now() - from;
}

export async function slowIn(theme: Awaited<ReturnType<Source["theme"]>>): Promise<Pick<Problem, "what" | "of">[]> {
  if (!theme || "why" in theme) return [];
  const found: Pick<Problem, "what" | "of">[] = [];
  const all = [...Object.entries(theme.drawings), ...Object.entries(theme.icons)];
  for (const [name, text] of all) {
    at(`the drawing ${name}`);
    try {
      const [colors, now] = [colorsFor(text), ["normal"]];
      const drawing = readDrawing(text, colors);
      const { width, height } = drawing;
      const address = asPicture(drawing, colors, now).slice('url("'.length, -'")'.length);
      let ms = await timeOf(address, width, height);
      // A PC that is busy can make any of them slow once.
      if (ms > LONG) ms = Math.min(ms, await timeOf(address, width, height));
      if (ms > LONG) found.push({ what: "slow", of: `The drawing ${name} takes ${Math.round(ms)} ms` });
    } catch {
      // The theme says itself which it can't draw.
    }
  }
  return found;
}

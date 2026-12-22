// What a picture does to the light of the page, as it is counted in turns.js. Pure.
import { NUMBERS } from "./turns.js";

/** Three numbers for each part: the light it adds, the red it adds beyond its green and blue, and how much it covers. */
export type Light = Float32Array;

/** Read from the px of a small picture. */
export function lightOf(pixels: Uint8ClampedArray): Light {
  const light = new Float32Array((pixels.length / 4) * NUMBERS);
  for (let from = 0, to = 0; from < pixels.length; from += 4, to += NUMBERS) {
    const share = pixels[from + 3] / 255;
    if (share === 0) continue;
    const [red, green, blue] = [pixels[from], pixels[from + 1], pixels[from + 2]];
    light[to] = ((0.2126 * red + 0.7152 * green + 0.0722 * blue) / 255) * share;
    light[to + 1] = ((red - green - blue) / 255) * share;
    light[to + 2] = share;
  }
  return light;
}

/** These pictures on one another, the lowest first. */
export function stacked(all: Light[]): Light {
  const light = all[0].slice();
  for (const top of all.slice(1))
    for (let i = 0; i < light.length; i += NUMBERS) {
      const left = 1 - top[i + 2];
      if (left === 1) continue;
      for (let k = i; k < i + NUMBERS; k++) light[k] = top[k] + light[k] * left;
    }
  return light;
}

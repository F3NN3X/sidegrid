// The page in little: each effect is drawn on it by itself before anybody sees it, and how light it is there is what is judged (flash.ts).
import { draw } from "./draw";
import { type Light, lightOf } from "./flash";
import { LITTLE } from "./limits";
import type { Mark } from "./marks";
import type { Box, Size } from "./messages";

export class Little {
  readonly #on: OffscreenCanvasRenderingContext2D;
  #across = 1;
  #down = 1;
  #shift = [0, 0];

  constructor() {
    // Read after each drawing: on a graphics card each time would be a wait for it.
    const on = new OffscreenCanvas(LITTLE, LITTLE).getContext("2d", { willReadFrequently: true });
    if (!on) throw new Error("there is nothing to draw on");
    this.#on = on;
  }

  size({ width, height }: Size) {
    const { canvas } = this.#on;
    const longer = Math.max(width, height, 1);
    [canvas.width, canvas.height] = [width, height].map((px) => Math.max(Math.round((px * LITTLE) / longer), 1));
    [this.#across, this.#down] = [canvas.width / Math.max(width, 1), canvas.height / Math.max(height, 1)];
  }

  /**
   * Moves the page by a part of a px. A gradient is only looked at in the middle of each px, and an effect that knew where that is could keep
   * those places still.
   */
  move() {
    this.#shift = [Math.random(), Math.random()];
  }

  lightOf(marks: Mark[], picture: (name: string) => ImageBitmap | undefined): Light {
    const on = this.#on;
    const { width, height } = on.canvas;
    on.clearRect(0, 0, width, height);
    on.save();
    on.translate(-this.#shift[0], -this.#shift[1]);
    on.scale(1, this.#down / this.#across);
    draw(on, marks, this.#across, picture);
    on.restore();
    return lightOf(on.getImageData(0, 0, width, height).data);
  }

  /** The parts under this box, by their place in what lightOf gives. */
  *under({ x, y, w, h }: Box): Iterable<number> {
    const { width, height } = this.#on.canvas;
    const [left, right] = [x * this.#across, (x + w) * this.#across].map((at) =>
      Math.min(Math.max(Math.round(at), 0), width),
    );
    const [top, bottom] = [y * this.#down, (y + h) * this.#down].map((at) =>
      Math.min(Math.max(Math.round(at), 0), height),
    );
    for (let row = top; row < bottom; row++) for (let i = left; i < right; i++) yield row * width + i;
  }
}

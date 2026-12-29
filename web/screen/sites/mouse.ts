// The mouse on a site: one thing after the other to the app, as that way promises no order. Moves that wait become one. No React.
import type { Spot } from "./spot.ts";

export interface Mouse {
  is: "move" | "down" | "up" | "leave" | "wheel" | "across";
  x: number;
  y: number;
  /** How far a wheel was turned: 120 is one notch, up or to the right. */
  by?: number;
  held?: boolean;
}

export class Mice {
  readonly #send: (site: Spot, mouse: Mouse) => Promise<unknown>;
  /** Hears the shape that the mouse has on the site, as CSS calls it. */
  shaped: (shape: string) => void = () => {};
  readonly #waiting: [Spot, Mouse][] = [];
  #isBusy = false;

  constructor(send: (site: Spot, mouse: Mouse) => Promise<unknown>) {
    this.#send = send;
  }

  async say(site: Spot, mouse: Mouse) {
    const last = this.#waiting.at(-1);
    const isSame = last?.[1].is === mouse.is && last[0].card === site.card && last[0].page === site.page;
    if (isSame && mouse.is === "move") last[1] = mouse;
    else if (isSame && mouse.by !== undefined) last[1] = { ...mouse, by: (last[1].by ?? 0) + mouse.by };
    else this.#waiting.push([site, mouse]);
    if (this.#isBusy) return;
    this.#isBusy = true;
    // What the app doesn't take is over: the next one can work.
    for (let next = this.#waiting.shift(); next; next = this.#waiting.shift()) {
      const shape = await this.#send(...next).catch(() => undefined);
      if (typeof shape === "string" && next[1].is !== "leave") this.shaped(shape);
    }
    this.#isBusy = false;
  }
}

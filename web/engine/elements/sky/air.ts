// What is large and soft in a sky: sun, moon, stars, clouds, fog and the light of a storm. Each is painted once and then only moved, for
// a gradient in each frame would cost far more. None of it is more solid than a picture behind a card is, so the text on it can be read.
import { seeded } from "./drops";

export interface Colors {
  drop: string;
  flake: string;
  cloud: string;
  fog: string;
  sun: string;
  moon: string;
  star: string;
  flash: string;
}
/** On a dark card and on a light one, where what is white wouldn't be seen. By night clouds are darker. */
export const ON_DARK: Colors = {
  drop: "#a9c8f2",
  flake: "#ffffff",
  cloud: "#c4d0e2",
  fog: "#cdd6e0",
  sun: "#ffcb66",
  moon: "#f1eddc",
  star: "#ffffff",
  flash: "#d5dcff",
};
export const ON_LIGHT: Colors = {
  drop: "#2f64a8",
  flake: "#6f94bd",
  cloud: "#6d819c",
  fog: "#7f8fa1",
  sun: "#ff9f0a",
  moon: "#5b6a9a",
  star: "#4a5a94",
  flash: "#8f7fe0",
};
/** How solid the two strips of clouds are together, where they are thickest. */
export const CLOUDED = 0.16;
export const NIGHT_CLOUD = "#8593bd";

type Painted = HTMLCanvasElement;
function painted(width: number, height: number, paint: (context: CanvasRenderingContext2D) => void): Painted {
  const canvas = document.createElement("canvas");
  [canvas.width, canvas.height] = [width, height];
  const context = canvas.getContext("2d");
  if (context) paint(context);
  return canvas;
}

/** A round light: how solid it is, from the middle to the edge. */
function light(
  context: CanvasRenderingContext2D,
  color: string,
  at: [x: number, y: number, r: number],
  solid: number[],
) {
  const [x, y, r] = at;
  const made = context.createRadialGradient(x, y, 0, x, y, r);
  solid.forEach((one, i) => {
    const hex = Math.round(one * 255)
      .toString(16)
      .padStart(2, "0");
    made.addColorStop(i / (solid.length - 1), `${color}${hex}`);
  });
  context.fillStyle = made;
  context.fillRect(x - r, y - r, r * 2, r * 2);
}

/** Where the sun and the moon are, as shares of the card. */
const [HIGH, ASIDE] = [0.22, 0.72];
const LIGHT = 256;

const sunOf = (color: string) =>
  painted(LIGHT, LIGHT, (context) => {
    const middle = LIGHT / 2;
    light(context, color, [middle, middle, middle], [0.14, 0.12, 0.08, 0.045, 0.02, 0.01, 0]);
    context.fillStyle = `${color}1f`;
    context.beginPath();
    context.arc(middle, middle, middle * 0.115, 0, Math.PI * 2);
    context.fill();
  });

const moonOf = (color: string) =>
  painted(LIGHT, LIGHT, (context) => {
    const middle = LIGHT / 2;
    const disc = (x: number, y: number, r: number) => {
      context.beginPath();
      context.arc(x, y, r, 0, Math.PI * 2);
      context.fill();
    };
    context.fillStyle = `${color}24`;
    disc(middle, middle, middle * 0.19);
    context.globalCompositeOperation = "destination-out";
    context.fillStyle = "#000";
    disc(middle + middle * 0.09, middle - middle * 0.04, middle * 0.165);
    context.globalCompositeOperation = "source-over";
    light(context, color, [middle, middle, middle], [0.08, 0.05, 0.025, 0.01, 0]);
  });

const [TILE, TALL] = [768, 192];
/** A strip of clouds whose end goes on at its beginning. */
const cloudsOf = (color: string) =>
  painted(TILE, TALL, (context) => {
    const random = seeded(11);
    for (let cloud = 0; cloud < 5; cloud++) {
      const middle = (cloud + 0.3 + random() * 0.4) * (TILE / 5);
      const foot = TALL * (0.45 + random() * 0.24);
      const wide = 60 + random() * 55;
      for (let i = 0; i < 9; i++) {
        const along = (i / 8) * 2 - 1;
        const r = (0.42 + random() * 0.26) * wide * (1 - 0.55 * along * along);
        const y = Math.max(foot - r * 0.55, r);
        for (const by of [-TILE, 0, TILE])
          light(context, color, [middle + along * wide + by, y, r], [0.8, 0.8, 0.78, 0.7, 0.3, 0]);
      }
    }
  });
const fogOf = (color: string) =>
  painted(LIGHT, LIGHT, (context) => light(context, color, [128, 128, 128], [1, 0.85, 0.5, 0.18, 0.04, 0]));

const STARS = 90;
const [LEFT, UP, OWN] = [new Float32Array(STARS), new Float32Array(STARS), new Float32Array(STARS)];
const random = seeded(23);
for (let i = 0; i < STARS; i++) [LEFT[i], UP[i], OWN[i]] = [random(), random() ** 1.4, random()];

export interface Room {
  width: number;
  height: number;
  /** Seconds since it began, at the speed it has. */
  time: number;
  /** How far the wind took the clouds, in px. */
  went: number;
}

export class Air {
  readonly #colors: Colors;
  #sun: Painted | undefined;
  #moon: Painted | undefined;
  #clouds: Painted | undefined;
  #fog: Painted | undefined;
  #flash: Painted | undefined;

  constructor(colors: Colors) {
    this.#colors = colors;
  }

  sun(context: CanvasRenderingContext2D, { width, height, time }: Room, share: number) {
    this.#sun ??= sunOf(this.#colors.sun);
    const r = Math.min(Math.min(width, height) * 0.95, 420);
    context.globalAlpha = share * (0.9 + 0.1 * Math.sin(time * 0.5));
    context.drawImage(this.#sun, width * ASIDE - r, height * HIGH - r, r * 2, r * 2);
  }

  moon(context: CanvasRenderingContext2D, { width, height }: Room, share: number) {
    this.#moon ??= moonOf(this.#colors.moon);
    const r = Math.min(Math.min(width, height) * 0.5, 180);
    context.globalAlpha = share;
    context.drawImage(this.#moon, width * ASIDE - r, height * HIGH - r, r * 2, r * 2);
  }

  /** So many of them twinkle, on the upper part of the card. */
  stars(context: CanvasRenderingContext2D, { width, height, time }: Room, share: number) {
    const count = Math.min(Math.ceil((width * height * share) / 7000) + 8, STARS);
    context.fillStyle = this.#colors.star;
    for (let i = 0; i < count; i++) {
      context.globalAlpha = 0.25 + 0.5 * (0.5 + 0.5 * Math.sin(time * (0.5 + OWN[i]) + i * 2.4));
      const size = OWN[i] > 0.8 ? 2 : 1.3;
      context.fillRect(LEFT[i] * width, UP[i] * height * 0.85, size, size);
    }
  }

  clouds(context: CanvasRenderingContext2D, { width, height, went }: Room, share: number) {
    this.#clouds ??= cloudsOf(this.#colors.cloud);
    this.#strip(
      context,
      this.#clouds,
      { width, went: went * 0.6, y: -0.06 * height, tall: 0.5 * height },
      0.085 * share,
    );
    this.#strip(context, this.#clouds, { width, went: went + 300, y: 0, tall: 0.72 * height }, 0.085 * share);
  }
  #strip(
    context: CanvasRenderingContext2D,
    clouds: Painted,
    { width, went, y, tall }: { width: number; went: number; y: number; tall: number },
    solid: number,
  ) {
    const wide = TILE * (tall / TALL) * 1.25;
    context.globalAlpha = solid;
    for (let x = (((went % wide) + wide) % wide) - wide; x < width; x += wide)
      context.drawImage(clouds, x, y, wide, tall);
  }

  fog(context: CanvasRenderingContext2D, { width, height, time, went }: Room, share: number) {
    this.#fog ??= fogOf(this.#colors.fog);
    context.globalAlpha = 0.05 * share;
    context.fillStyle = this.#colors.fog;
    context.fillRect(0, 0, width, height);
    context.globalAlpha = 0.08 * share;
    const [wide, tall] = [Math.max(width * 0.9, height * 1.6), height * 0.5];
    const room = width + wide;
    for (let i = 0; i < 6; i++) {
      const by = (i * 0.37 * room + (went + time * 8) * (0.5 + OWN[i])) % room;
      const y = height * (0.12 + 0.15 * i) + Math.sin(time * 0.2 + i * 2) * height * 0.04;
      context.drawImage(this.#fog, (by < 0 ? by + room : by) - wide, y - tall / 2, wide, tall);
    }
  }

  /** The light of a storm from behind its clouds: `share` of it, and how far across it is. */
  flash(context: CanvasRenderingContext2D, { width, height }: Room, share: number, across: number) {
    this.#flash ??= fogOf(this.#colors.flash);
    const [wide, tall] = [Math.max(height * 1.4, width * 0.35), height * 0.9];
    context.globalAlpha = 0.18 * share;
    context.drawImage(this.#flash, across * width - wide, 0.12 * height - tall, wide * 2, tall * 2);
  }
}

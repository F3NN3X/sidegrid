// A sky on one canvas. Nothing is laid out and no node is made for a frame, and none is drawn while nobody can see it.
import { nextFrame } from "../../frames";
import { contrast, mix } from "../../theme/colors";
import { Air, CLOUDED, NIGHT_CLOUD, ON_DARK, ON_LIGHT, type Room } from "./air";
import { type Fall, hail, rain, seeded, snow } from "./drops";
import { type Weather, weatherOf } from "./weather";

export interface How {
  /** A word of weather.ts. Undefined: nobody knows. */
  kind?: string;
  isNight: boolean;
  /** m/s to the right. */
  wind: number;
  /** Shares: 1 is usual. */
  strength: number;
  speed: number;
  hasLightning: boolean;
  hasClouds: boolean;
  /** What is seen on a light card has other colours. */
  isLight: boolean;
  /** The colours of the text and of what is written smaller on the card, and its own. */
  text: string;
  label: string;
  card: string;
  /** With less movement it is one picture. */
  isCalm: boolean;
}

/**
 * So many ms are between two drawings: 30 a second for what falls, or 20 on a card of more than `LARGE` square px, and 10 for what only
 * drifts. The browser puts the whole card together again for each, which is most of what a sky costs. A timer waits for most of that, so
 * nobody is asked for frames in which nothing is drawn.
 */
const [FALLS, SLOWER, LARGE, DRIFTS, EARLY] = [32, 48, 315_000, 100, 14];
/** After a wait, such as on a dark display, it goes on where it was. */
const LONGEST = 0.2;
/** A large card has no more drops than this, and a small one has a few. */
const [MOST_RAIN, MOST_SNOW, MOST_HAIL, FEWEST] = [320, 500, 150, 8];
/** The browser carries the whole canvas to the display for each picture, so what a sky costs is how many pixels it has. */
const MOST_PIXELS = 320_000;
/** The contrast that a text and what is written smaller keep, also over a drop in front of a cloud. */
const [TEXT, LABEL] = [4.5, 3];
/** More solid than this no drop is. */
const SOLIDEST = 0.55;
/**
 * A light comes once in so many seconds, at another moment of the first of them each time: two are at least 5 s apart. All cards of a page
 * go by its clock, so they light together.
 */
const [EVERY, WITHIN] = [10, 6];
/** It comes and goes softly, in seconds. */
const [COMES, GOES, GONE] = [0.18, 0.4, 2.2];
/** Clouds drift a little without wind too, in px a second. */
const [DRIFT, BLOWN] = [7, 3];

const countOf = (each: number, area: number, strength: number, most: number) =>
  each > 0 ? Math.min(Math.max(Math.round(each * strength * (area / 100_000) ** 0.8), FEWEST), most) : 0;

/** How solid a drop of this color can be with the text still readable on it. */
function solidOf(color: string, cloud: string, clouds: number, { text, label, card }: How): number {
  const under = mix(card, cloud, CLOUDED * clouds);
  for (let solid = SOLIDEST; solid > 0.04; solid -= 0.02) {
    const seen = mix(under, color, solid);
    if (contrast(text, seen) >= TEXT && contrast(label, seen) >= LABEL) return solid;
  }
  return 0.04;
}

export class Moving {
  readonly #canvas: HTMLCanvasElement;
  #how: How | undefined;
  #said = "";
  #weather: Weather | undefined;
  #air = new Air(ON_DARK);
  #isAway = true;
  #size: [number, number] = [0, 0];
  /** When it was drawn last. */
  #last = 0;
  /** Of rain, and of snow and hail. */
  #solid: [drops: number, flakes: number] = [0, 0];
  readonly #room: Room = { width: 0, height: 0, time: 0, went: 0 };
  readonly #fall: Fall = { width: 0, height: 0, scale: 1, time: 0, wind: 0, count: 0, color: "", solid: 0 };
  #timer: ReturnType<typeof setTimeout> | undefined;
  /** Calls off the next one. */
  #next: (() => void) | undefined;

  constructor(canvas: HTMLCanvasElement) {
    this.#canvas = canvas;
  }

  size(width: number, height: number) {
    this.#size = [width, height];
    this.#fit();
    this.#again();
  }

  /** Whether there is a sky. */
  go(how: How): boolean {
    const said = JSON.stringify(how);
    if (said === this.#said) return this.#weather !== undefined;
    const { isLight, isNight, kind } = how;
    if (this.#how?.isLight !== isLight || this.#how?.isNight !== isNight)
      this.#air = new Air(isLight ? ON_LIGHT : isNight ? { ...ON_DARK, cloud: NIGHT_CLOUD } : ON_DARK);
    [this.#how, this.#said, this.#weather] = [how, said, weatherOf(kind, isNight)];
    const { drop, flake, cloud } = isLight ? ON_LIGHT : ON_DARK;
    const clouds = how.hasClouds ? (this.#weather?.clouds ?? 0) : 0;
    // Where two kinds fall, one can be in front of the other.
    const { rain = 0, snow = 0, hail = 0 } = this.#weather ?? {};
    const each = rain > 0 && snow + hail > 0 ? 0.6 : 1;
    this.#solid = [each * solidOf(drop, cloud, clouds, how), each * solidOf(flake, cloud, clouds, how)];
    this.#fit();
    this.#again();
    return this.#weather !== undefined;
  }

  /** Nobody can see it: what is on the canvas stays, and nothing runs. */
  away(isAway: boolean) {
    if (isAway === this.#isAway) return;
    this.#isAway = isAway;
    this.#again();
  }

  close() {
    clearTimeout(this.#timer);
    this.#next?.();
    this.#next = undefined;
  }

  /** What is only soft is drawn small: that is seen no worse, and costs a quarter. The rest is as sharp as it can be for what it costs. */
  #fit() {
    const { stars = 0, rain = 0, snow = 0, hail = 0 } = this.#weather ?? {};
    const [wide, high] = this.#size;
    const sharp = Math.min(Math.sqrt(MOST_PIXELS / Math.max(wide * high, 1)), 1);
    const scale = stars + rain + snow + hail > 0 ? sharp : 0.5 * sharp;
    const [width, height] = this.#size.map((one) => Math.round(one * scale));
    if (this.#canvas.width !== width) this.#canvas.width = width;
    if (this.#canvas.height !== height) this.#canvas.height = height;
  }

  /** Draws it now, and goes on from there. */
  #again() {
    this.close();
    if (!this.#isAway) this.#run();
  }

  #run = () => {
    const [width, height] = this.#size;
    if (!this.#how || !this.#weather || width < 1 || height < 1) return;
    const now = performance.now();
    const { rain, snow, hail } = this.#weather;
    const least = rain + snow + hail > 0 ? (width * height > LARGE ? SLOWER : FALLS) : DRIFTS;
    this.#draw(this.#how, this.#weather, Math.min((now - this.#last) / 1000, LONGEST));
    this.#last = now;
    if (this.#how.isCalm) return;
    this.#timer = setTimeout(() => this.#ask(now + least), least - EARLY);
  };
  #ask(from: number) {
    this.#next = nextFrame(() => {
      if (performance.now() < from) this.#ask(from);
      else this.#run();
    });
  }

  #draw(how: How, weather: Weather, seconds: number) {
    const context = this.#canvas.getContext("2d");
    if (!context) return;
    const [width, height] = this.#size;
    const { strength, speed, wind, hasClouds, isLight, isCalm } = how;
    const [room, fall, air] = [this.#room, this.#fall, this.#air];
    // More than usual is more drops and stars. What is large would hide the text.
    const solid = Math.min(strength, 1);
    const passed = isCalm ? 0 : seconds;
    [room.width, room.height] = [width, height];
    room.time += passed * speed;
    room.went += passed * speed * (wind * BLOWN + (wind < 0 ? -DRIFT : DRIFT));
    const scale = this.#canvas.width / width;
    context.setTransform(scale, 0, 0, this.#canvas.height / height, 0, 0);
    context.clearRect(0, 0, width, height);
    if (weather.sun > 0) air.sun(context, room, weather.sun * solid);
    if (weather.moon > 0) air.moon(context, room, weather.moon * solid);
    if (weather.stars > 0) air.stars(context, room, weather.stars * strength);
    if (hasClouds && weather.clouds > 0) air.clouds(context, room, weather.clouds * solid);
    if (hasClouds && weather.fog > 0) air.fog(context, room, weather.fog * solid);
    if (weather.storms && how.hasLightning && !isCalm) this.#storm(context);

    const { drop, flake } = isLight ? ON_LIGHT : ON_DARK;
    const area = width * height;
    [fall.width, fall.height, fall.time, fall.wind] = [width, height, room.time, wind];
    fall.scale = Math.min(Math.max(height / 700, 0.4), 1);
    [fall.color, fall.solid] = [drop, this.#solid[0]];
    fall.count = countOf(weather.rain, area, strength, MOST_RAIN);
    if (fall.count > 0) rain(context, fall);
    [fall.color, fall.solid] = [flake, this.#solid[1]];
    fall.count = countOf(weather.snow, area, strength, MOST_SNOW);
    if (fall.count > 0) snow(context, fall);
    fall.count = countOf(weather.hail, area, strength, MOST_HAIL);
    if (fall.count > 0) hail(context, fall);
    context.globalAlpha = 1;
  }

  /** How fast the rest moves has no say in it: a light never comes more often. */
  #storm(context: CanvasRenderingContext2D) {
    const now = performance.now() / 1000;
    const round = Math.floor(now / EVERY);
    const random = seeded(round * 7919 + 31);
    random();
    const since = now - round * EVERY - 1 - random() * (WITHIN - 1);
    if (since <= 0 || since > GONE) return;
    const share = since < COMES ? since / COMES : Math.exp((COMES - since) / GOES);
    this.#air.flash(context, this.#room, share, 0.1 + 0.8 * random());
  }
}

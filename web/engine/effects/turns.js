// @ts-check
// Counts how often each part of a picture turns between light and dark, or to red and back. Part by part, so that one half that goes light
// while the other goes dark is found too, and a small thing that blinks isn't. The page has it for what it draws, and the checker of themes
// (effect.js in sidegrid-formats) for what an effect draws there: one rule for both.
//
// In the checker an effect runs beside this and can change what the language brings. So what `see` needs is kept here before it can.
const { Float32Array: Halves, Float64Array: Wholes, Int8Array: Ways, Uint8Array: Places } = globalThis;
const { abs, floor, max } = Math;

/** More changes than this in a second, over more than this share of the page, can make people ill: two are a flash. */
export const MOST_CHANGES = 6;
export const FLASH_SHARE = 0.25;
/** What counts as a change of light or of red, from 0 to 1. */
const CHANGE = 0.1;
const SECOND = 1000;

/**
 * A picture is three numbers for each part, for what it does to whatever is under it: the light it adds, the red it adds beyond its green
 * and blue, and how much it covers. What an effect is drawn over isn't known: it can be a picture, a white card or a black page.
 */
export const NUMBERS = 3;
/** What it is looked at over: black, grey and white. A flash that one of them hides is there on another. */
const GROUNDS = [0, 0.5, 1];
/** All that is watched of a part: its light over each of them, and its red. */
const SIGNS = GROUNDS.length + 1;
const KEPT = MOST_CHANGES + 1;

export class Flashes {
  #parts = 0;
  /** @type {Float32Array | undefined} */
  #last;
  /** The highest or the lowest each sign was since it last turned, and which way it goes. */
  #ends = new Halves(0);
  #ways = new Ways(0);
  /** When each sign turned, the last few times, one after the other. */
  #turns = new Wholes(0);
  #next = new Places(0);
  /** Until when each part has turned too often. */
  #until = new Wholes(0);

  /**
   * Takes what is drawn now. Gives the share of the page that turned too often within a second.
   * @param {Float32Array} light
   * @param {number} now
   */
  see(light, now) {
    const parts = light.length / NUMBERS;
    const last = this.#last;
    if (parts !== this.#parts) this.#size(parts);
    if (!last || last.length !== light.length) this.#begin(light);
    this.#last = light;
    let many = 0;
    for (let part = 0, at = 0; part < parts; part++, at += NUMBERS) {
      if (last && (light[at] !== last[at] || light[at + 1] !== last[at + 1] || light[at + 2] !== last[at + 2]))
        for (let sign = 0; sign < SIGNS; sign++) this.#follow(part, sign, signOf(light, part, sign), now);
      if (this.#until[part] > now) many++;
    }
    return many / parts;
  }

  /** @param {number} parts */
  #size(parts) {
    this.#parts = parts;
    this.#ends = new Halves(parts * SIGNS);
    this.#ways = new Ways(parts * SIGNS);
    this.#turns = new Wholes(parts * SIGNS * KEPT);
    this.#next = new Places(parts * SIGNS);
    this.#until = new Wholes(parts);
    for (let i = 0; i < parts * SIGNS * KEPT; i++) this.#turns[i] = -Infinity;
    for (let i = 0; i < parts; i++) this.#until[i] = -Infinity;
  }

  /**
   * Follows the light from this picture on. What was counted stays: an effect could flash round the moment it is forgotten.
   * @param {Float32Array} light
   */
  #begin(light) {
    for (let i = 0; i < this.#parts * SIGNS; i++) {
      this.#ends[i] = signOf(light, floor(i / SIGNS), i % SIGNS);
      this.#ways[i] = 0;
    }
  }

  /**
   * @param {number} part
   * @param {number} sign
   * @param {number} value
   * @param {number} now
   */
  #follow(part, sign, value, now) {
    const i = part * SIGNS + sign;
    const by = value - this.#ends[i];
    if (this.#ways[i] * by > 0) this.#ends[i] = value;
    else if (abs(by) > CHANGE) {
      this.#ways[i] = by > 0 ? 1 : -1;
      this.#ends[i] = value;
      this.#turn(part, sign, now);
    }
  }

  /**
   * @param {number} part
   * @param {number} sign
   * @param {number} now
   */
  #turn(part, sign, now) {
    const i = part * SIGNS + sign;
    this.#turns[i * KEPT + this.#next[i]] = now;
    this.#next[i] = (this.#next[i] + 1) % KEPT;
    // The oldest of them is the one that is written over next.
    const until = this.#turns[i * KEPT + this.#next[i]] + SECOND;
    if (until > this.#until[part]) this.#until[part] = until;
  }

  /**
   * Something that isn't drawn here turned these parts so many times.
   * @param {Iterable<number>} parts
   * @param {number} times
   * @param {number} now
   */
  also(parts, times, now) {
    for (const part of parts)
      if (part < this.#parts) for (let i = 0; i < SIGNS * times; i++) this.#turn(part, i % SIGNS, now);
  }

  /**
   * The parts that turned too often.
   * @param {number} now
   */
  over(now) {
    /** @type {number[]} */
    const parts = [];
    for (let part = 0; part < this.#parts; part++) if (this.#until[part] > now) parts.push(part);
    return parts;
  }

  /**
   * How often these parts turned in the last second, all together. Of each it knows the last few times.
   * @param {number[]} parts
   * @param {number} now
   */
  turned(parts, now) {
    const each = SIGNS * KEPT;
    let turns = 0;
    for (const part of parts)
      for (let i = part * each; i < (part + 1) * each; i++) if (now - this.#turns[i] < SECOND) turns++;
    return turns;
  }

  /** The next picture is looked at from another place, so that it is another is no change of light. */
  moved() {
    this.#last = undefined;
  }

  /** Begins again with nothing counted. */
  forget() {
    this.#last = undefined;
    this.#parts = 0;
  }
}

/**
 * @param {Float32Array} light
 * @param {number} part
 * @param {number} sign
 */
function signOf(light, part, sign) {
  const at = part * NUMBERS;
  return sign < GROUNDS.length ? light[at] + (1 - light[at + 2]) * GROUNDS[sign] : max(light[at + 1], 0);
}

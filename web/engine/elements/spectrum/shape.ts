// From the bands as they come to how high each is drawn: the scale, the tilt and the boost, as 1.x has them. Pure.

/** The dB that the bands go over: their 0 and their 100 are these. */
export const [QUIETEST, LOUDEST] = [-70, 0];
/** The pitches they go over, in Hz: each band is as wide to the ear as the others. */
const [LOWEST, HIGHEST] = [40, 16_000];

/** Where a boost puts the highest, how much it lifts at most, and how many ms it takes to follow what gets louder and quieter. */
const [NEAR_TOP, MOST, UP, DOWN] = [0.9, 4, 150, 3000];
/** So near is there. */
const NEAR = 0.002;

export interface Shape {
  low: number;
  high: number;
  /** In dB for each octave. */
  tilt: number;
  isBoosted: boolean;
  /** How many times as high each is, after the boost. */
  gain: number;
}
export const PLAIN: Shape = { low: QUIETEST, high: LOUDEST, tilt: 0, isBoosted: false, gain: 1 };

/** How loud it was lately, for the boost. */
export interface Lately {
  highest: number;
  at?: number;
  /** The boost has followed the sound to where it is. Else it goes on, also when the sound stays the same. */
  rests?: boolean;
}

/** How many octaves the middle of a band is over 1 kHz. */
const octaves = (i: number, count: number) => Math.log2((LOWEST * (HIGHEST / LOWEST) ** ((i + 0.5) / count)) / 1000);

/** How much a boost lifts them now. */
function lift(all: number[], lately: Lately, now: number): number {
  const highest = Math.max(0, ...all);
  // Silence says nothing of how loud the next sound is.
  if (highest > 0) {
    // After a rest it begins to move only now.
    const from = lately.rests && highest !== lately.highest ? now : lately.at;
    const by = from === undefined ? 1 : 1 - Math.exp(-(now - from) / (highest > lately.highest ? UP : DOWN));
    lately.highest += (highest - lately.highest) * by;
    lately.at = now;
    lately.rests = Math.abs(highest - lately.highest) < NEAR;
    if (lately.rests) lately.highest = highest;
  }
  return Math.min(MOST, NEAR_TOP / Math.max(lately.highest, NEAR_TOP / MOST));
}

/** How high each band is, from 0 to 1. A silent one is nothing, however much it is lifted. */
export function shaped(
  bands: number[],
  { low, high, tilt, isBoosted, gain }: Shape,
  lately: Lately,
  now: number,
): number[] {
  const all = bands.map((band, i) => {
    if (!(band > 0)) return 0;
    const db = QUIETEST - (band / 100) * QUIETEST + (tilt === 0 ? 0 : tilt * octaves(i, bands.length));
    return Math.min(Math.max((db - low) / (high - low), 0), 1);
  });
  const times = (isBoosted ? lift(all, lately, now) : 1) * gain;
  return times === 1 ? all : all.map((one) => Math.min(one * times, 1));
}

/** As many bars as this have a pitch of their own each. */
const PITCHES = 32;

/** The highest of the bands in each of `count` places. More places than there are pitches are filled in between them, evenly. */
export function placed(bands: number[], count: number): number[] {
  if (count > PITCHES && count > bands.length && bands.length > 1)
    return Array.from({ length: count }, (_, i) => {
      const at = Math.min(Math.max(((i + 0.5) * bands.length) / count - 0.5, 0), bands.length - 1);
      const [before, share] = [Math.floor(at), at % 1];
      return bands[before] + ((bands[before + 1] ?? bands[before]) - bands[before]) * share;
    });
  return Array.from({ length: count }, (_, i) => {
    const from = Math.floor((i * bands.length) / count);
    const to = Math.max(Math.ceil(((i + 1) * bands.length) / count), from + 1);
    return Math.max(0, ...bands.slice(from, to));
  });
}

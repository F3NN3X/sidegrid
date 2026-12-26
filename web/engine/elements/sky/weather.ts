// What there is in the sky for each kind of weather. Pure.

export interface Weather {
  /** Shares, from 0 to 1. */
  sun: number;
  moon: number;
  stars: number;
  clouds: number;
  fog: number;
  /** How many of them on a card of 100 000 square px. A larger one has a little fewer for its size. */
  rain: number;
  snow: number;
  hail: number;
  storms: boolean;
}
const NOTHING: Weather = { sun: 0, moon: 0, stars: 0, clouds: 0, fog: 0, rain: 0, snow: 0, hail: 0, storms: false };

/** The words of weather.kind, without what they say of the night, and hail, which it calls a storm. */
const KINDS: Record<string, Partial<Weather>> = {
  clear: { sun: 1, moon: 1, stars: 1 },
  partly: { sun: 0.8, moon: 0.8, stars: 0.5, clouds: 0.6 },
  cloud: { clouds: 1 },
  wind: { clouds: 0.8 },
  fog: { fog: 1 },
  drizzle: { rain: 20, clouds: 0.7 },
  rain: { rain: 45, clouds: 0.9 },
  sleet: { rain: 22, snow: 42, clouds: 0.8 },
  snow: { snow: 95, clouds: 0.5 },
  hail: { rain: 10, hail: 32, clouds: 0.9 },
  storm: { rain: 52, clouds: 1, storms: true },
};

/** Undefined: nobody knows what the weather is. */
export function weatherOf(kind: string | undefined, isNight: boolean): Weather | undefined {
  const found = kind === undefined || !Object.hasOwn(KINDS, kind) ? undefined : KINDS[kind];
  return found && { ...NOTHING, ...found, ...(isNight ? { sun: 0 } : { moon: 0, stars: 0 }) };
}

const NIGHT = "-night";
/** A word of weather.kind, taken apart. `isNight` is undefined where the word doesn't say it. */
export function toldBy(word: unknown): { kind?: string; isNight?: boolean } {
  if (typeof word !== "string") return {};
  if (word.endsWith(NIGHT)) return { kind: word.slice(0, -NIGHT.length), isNight: true };
  return { kind: word, isNight: word === "clear" || word === "partly" ? false : undefined };
}

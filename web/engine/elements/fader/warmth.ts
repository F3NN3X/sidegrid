// The colours of white light, from warm to cold. Pure.

const [COLDEST, WARMEST] = [40000, 1000];
const hex = (part: number) =>
  Math.round(Math.min(Math.max(part, 0), 255))
    .toString(16)
    .padStart(2, "0");

/** The colour of light of so many kelvin on a screen: Tanner Helland's curves through the measured ones. */
export function whiteOf(kelvin: number): string {
  const k = Math.min(Math.max(kelvin, WARMEST), COLDEST) / 100;
  const red = k <= 66 ? 255 : 329.698727446 * (k - 60) ** -0.1332047592;
  const green = k <= 66 ? 99.4708025861 * Math.log(k) - 161.1195681661 : 288.1221695283 * (k - 60) ** -0.0755148492;
  const blue = k >= 66 ? 255 : k <= 19 ? 0 : 138.5177312231 * Math.log(k - 10) - 305.0447927307;
  return `#${hex(red)}${hex(green)}${hex(blue)}`;
}

/** How many colours a ramp is made of. */
const STOPS = 7;
/** The colours of a lamp from its lowest to its highest, evenly along that. */
export const rampOf = (low: number, high: number): string[] =>
  Array.from({ length: STOPS }, (_, i) => whiteOf(low + ((high - low) * i) / (STOPS - 1)));

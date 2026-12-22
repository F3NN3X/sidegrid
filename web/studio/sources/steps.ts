/** What a value was from a moment on. Null: nobody knows. */
export interface Reading {
  at: number;
  value: number | null;
}

const round = (number: number) => Math.round(number * 100) / 100;

/**
 * Readings as a line in a box of 100 by 100, from one moment to another. A value stays until it is another one: they are steps. Where nobody
 * knows it is a gap. Pure.
 */
export function stepsOf(readings: readonly Reading[], from: number, to: number) {
  const shown = readings
    .map(({ at, value }, i) => ({ begin: Math.max(at, from), end: Math.min(readings[i + 1]?.at ?? to, to), value }))
    .filter(({ begin, end }) => end > begin);
  const numbers = shown.flatMap(({ value }) => (value === null ? [] : [value]));
  if (numbers.length === 0) return { path: "" };
  const [least, most] = [Math.min(...numbers), Math.max(...numbers)];
  const x = (at: number) => round(((at - from) / (to - from)) * 100);
  // One that stays the same is in the middle. The others keep off the edges.
  const y = (value: number) => (most === least ? 50 : round(90 - ((value - least) / (most - least)) * 80));
  let path = "";
  let isDown = false;
  for (const { begin, end, value } of shown) {
    if (value !== null) path += `${isDown ? "V" : `M${x(begin)} `}${y(value)}H${x(end)}`;
    isDown = value !== null;
  }
  return { path, least, most };
}

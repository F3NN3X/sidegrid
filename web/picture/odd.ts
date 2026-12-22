// What is odd among the cards of a sweep. Apart from what draws them, so that it needs no page.
type Size = { width: number; height: number };

/** What there is to see on a card, by the kind of element. */
export type Shows = Map<string, number>;
export interface Cell {
  width: number;
  height: number;
  layout?: string;
  isTooSmall: boolean;
  cut: string[];
  shows: Shows;
}
/** One kind of oddity of one preset, and the sizes where it is. The more there are, the worse. */
export interface Odd {
  what: "too small" | "cut" | "less";
  preset: string;
  at: string[];
  /** Of the first of them. */
  of: string;
}

/** What a card shows less of than another: nothing when it shows more of anything. */
export function lessThan(shows: Shows, other: Shows): string | undefined {
  const kinds = [...new Set([...shows.keys(), ...other.keys()])];
  const more = kinds.map((kind) => [kind, (other.get(kind) ?? 0) - (shows.get(kind) ?? 0)] as const);
  const gone = more.filter(([, by]) => by > 0);
  if (gone.length === 0 || more.some(([, by]) => by < 0)) return undefined;
  return gone.map(([kind, by]) => `${by} ${kind}`).join(", ");
}

export const sizeOf = ({ width, height }: Size) => `${width}x${height}`;

const holds = (big: Size, little: Size) => big !== little && little.width <= big.width && little.height <= big.height;
/** By the one side, and then by the other. */
const bySize = (side: keyof Size, then: keyof Size) => (a: Size, b: Size) => a[side] - b[side] || a[then] - b[then];
const ORDERS = [bySize("width", "height"), bySize("height", "width")];

/** What is odd among the cards of one preset. */
export function oddOf(preset: string, cells: Cell[], [width, height]: [number, number]): Odd[] {
  const small: string[] = [];
  const less: string[] = [];
  let [fits, shown] = ["", ""];
  const roomy = cells.filter((one) => !one.isTooSmall);
  const usual = cells.find((one) => one.width === width && one.height === height);
  // The usual one is between the others: the next larger ones are held to it as well.
  const larger = usual ? cells.filter((one) => holds(one, usual)) : [];
  const next = new Set(ORDERS.map((order) => larger.toSorted(order)[0]));
  for (const one of cells) {
    const smaller = roomy.filter((other) => holds(one, other));
    const nearest = ORDERS.map((order) => smaller.toSorted(order).at(-1));
    if (usual && next.has(one) && smaller.includes(usual)) nearest.push(usual);
    if (one.isTooSmall) {
      if (smaller.length === 0) continue;
      small.push(sizeOf(one));
      fits ||= sizeOf(nearest[0] as Cell);
      continue;
    }
    // Only against the nearest smaller ones: what is less than far smaller ones is said where it begins.
    for (const other of nearest) {
      const gone = other && lessThan(one.shows, other.shows);
      if (!gone) continue;
      less.push(sizeOf(one));
      const ways = one.layout === other.layout ? "" : `, as ${one.layout} and not ${other.layout}`;
      shown ||= `${gone} less than ${sizeOf(other)}${ways}`;
      break;
    }
  }
  const cut = cells.filter((one) => one.cut.length > 0);
  const all: Odd[] = [
    { what: "too small", preset, at: small, of: `${fits} has room` },
    { what: "cut", preset, at: cut.map(sizeOf), of: cut[0]?.cut.slice(0, 2).join("; ") ?? "" },
    { what: "less", preset, at: less, of: shown },
  ];
  return all.filter((one) => one.at.length > 0);
}

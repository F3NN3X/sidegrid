// The values as one list of lines: a line for each source, under it one for each of its devices, and under those the values. Pure.
import type { WireValue } from "../../formats/types.ts";

export interface Listed extends WireValue {
  /** The title of its source. */
  from: string;
  /** What in the PC it is of, where the label says it. */
  device?: string;
}

/** `depth`: how many groups it is in. */
export type Line =
  | { is: "group"; id: string; title: string; count: number; depth: number; isFolded: boolean }
  | { is: "value"; id: string; value: Listed; depth: number };

/** The groups that this one is in, the outer first. */
export function groupsOf({ source, device }: Listed): string[] {
  return device ? [source, `${source}/${device}`] : [source];
}

/** The same in the order they came, by what this says of each. */
function by<T>(all: readonly T[], of: (one: T) => string | undefined): Map<string | undefined, T[]> {
  const groups = new Map<string | undefined, T[]>();
  for (const one of all) {
    const own = groups.get(of(one));
    if (own) own.push(one);
    else groups.set(of(one), [one]);
  }
  return groups;
}

/** `isOne`: they are all of one source, which needs no line then. */
export function linesOf(all: readonly Listed[], isOne: boolean, folded: ReadonlySet<string>): Line[] {
  const lines: Line[] = [];
  const group = (id: string, title: string, count: number, depth: number) => {
    const isFolded = folded.has(id);
    lines.push({ is: "group", id, title, count, depth, isFolded });
    return !isFolded;
  };
  for (const [source = "", own] of by(all, (one) => one.source)) {
    if (!isOne && !group(source, own[0]?.from ?? source, own.length, 0)) continue;
    const devices = by(own, (one) => one.device);
    // First those of no device, or they would seem to be of the last one.
    for (const device of [undefined, ...[...devices.keys()].filter(Boolean)]) {
      const those = devices.get(device) ?? [];
      if (device && !group(`${source}/${device}`, device, those.length, isOne ? 0 : 1)) continue;
      const depth = Number(!isOne) + Number(device !== undefined);
      for (const value of those) lines.push({ is: "value", id: value.id, value, depth });
    }
  }
  return lines;
}

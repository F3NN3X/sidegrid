// What a widget says of how a meter is drawn, and the colours that lie along it.
import type { MeterLook } from "../../../formats/types";
import type { Scope } from "../../scope";
import type { Look } from "../../values/readers";
import { isCalm, numberOf, switchOf, wordOf } from "../sound/given";
import { RAMPS, type Stops, spread } from "../spectrum/tones";

const STYLES = ["bars", "segments", "needle", "ring", "mirror", "scroll"] as const;
const COLORINGS = ["one", "levels", "ramp", "thermal", "viridis", "magma", "ice", "synth", "mono"] as const;
/** The styles that are drawn on a canvas. */
export const FACES = ["needle", "ring", "mirror", "scroll"] as const;
export type Face = (typeof FACES)[number];
export type Coloring = (typeof COLORINGS)[number];

export interface OwnLook {
  style?: (typeof STYLES)[number];
  /** Undefined: as many as there is room for. */
  cells?: number;
  coloring?: Coloring;
  sides: boolean;
  readings: boolean;
  clip: boolean;
}
const NONE: OwnLook = { sides: false, readings: false, clip: false };

/** A word that isn't one of them, such as theme, leaves it to the theme. */
export function lookOf(spec: MeterLook | undefined, scope: Scope): (look: Look) => OwnLook {
  if (!spec) return () => NONE;
  const [style, coloring] = [wordOf(scope, spec.style, STYLES), wordOf(scope, spec.coloring, COLORINGS)];
  const cells = numberOf(scope, spec.cells, 0, 64);
  const [sides, readings, clip] = [spec.sides, spec.readings, spec.clip].map((one) => switchOf(scope, one));
  return (look) => {
    const now = style(look);
    return {
      // With less movement nothing runs by.
      style: now === "scroll" && isCalm() ? "mirror" : now,
      cells: Math.round(cells(look) ?? 0) || undefined,
      coloring: coloring(look),
      sides: sides(look),
      readings: readings(look),
      clip: clip(look),
    };
  };
}

export const faceOf = ({ style }: OwnLook): Face | undefined => FACES.find((one) => one === style);

const shape = (role: string) => `var(--shape-${role})`;

/**
 * The colours along a meter from its quiet end to its loud one. Without a colouring each begins where its level does, and `ends` are where
 * amber and red begin.
 */
export function stopsOf(coloring: Coloring | undefined, [amber, red]: [number, number]): Stops {
  if (coloring === "one") return spread([shape("lit"), shape("lit")]);
  if (coloring === "ramp") return spread([shape("lit"), shape("series-2"), shape("series-3")]);
  if (coloring === "levels")
    return [
      [shape("ok"), Math.min(amber, 1) * 0.6],
      [shape("warning"), Math.min(amber, 1)],
      [shape("danger"), Math.min(red, 1)],
    ];
  if (coloring) return spread(RAMPS[coloring] ?? []);
  const [first, last] = [Math.min(amber, 1), Math.min(red, 1)];
  return [
    [shape("lit"), 0],
    [shape("lit"), first],
    [shape("warning"), first],
    [shape("warning"), last],
    [shape("danger"), last],
    [shape("danger"), 1],
  ];
}

/** The same as a background for a bar that lies or stands. */
export const asGradient = (stops: Stops, isUpright: boolean) =>
  `linear-gradient(${isUpright ? 0 : 90}deg, ${stops.map(([color, at]) => `${color} ${(at * 100).toFixed(1)}%`).join(", ")})`;

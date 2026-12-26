// Ready looks for a rail. Each only fills in the fields that can be changed one by one too. Pure.
import type { Pinned, RailItem, RailStyle } from "../../../../formats/types.ts";
import { put } from "../../../files/fields.ts";
import { same } from "../../../files/parts.ts";

interface Look {
  id: string;
  title: string;
  /** Undefined: all as the theme has it. */
  style?: RailStyle;
  /** Whether the keys show their names. Undefined: as they do now. */
  labels?: boolean;
}

export const READY: readonly Look[] = [
  { id: "theme", title: "As the theme" },
  { id: "large", title: "Large with names", style: { icons: "L", names: "L" }, labels: true },
  { id: "icons", title: "Only icons", style: { icons: "L", mark: "color", space: "wide" }, labels: false },
  { id: "small", title: "Small and close", style: { icons: "S", names: "S", space: "close" }, labels: false },
];

const hasLabels = (one: RailItem) => "pages" in one || "title" in one;

export function lookOn(item: Pinned, id: string): Pinned {
  const look = READY.find((one) => one.id === id);
  if (!look || !item.rail) return item;
  const { style, labels } = look;
  const next = put(item, "style", style);
  if (labels === undefined) return next;
  const rail = item.rail.map((one) =>
    hasLabels(one) ? put(one as { labels?: boolean }, "labels", labels || undefined) : one,
  );
  return { ...next, rail: rail as Pinned["rail"] };
}

/** The one that is on. Undefined: something was changed since, or it was made by hand. */
export const wornLook = (item: Pinned): string | undefined => READY.find(({ id }) => same(lookOn(item, id), item))?.id;

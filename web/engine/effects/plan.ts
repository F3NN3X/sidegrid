// Which effects a page has now: what the theme brings, without what the user switched off and what had to be stopped. Pure, but for the
// memory of what they did.
import type { Effects, OwnEffect } from "../../formats/types";
import { Known } from "../scripts/known";
import type { Outfit } from "../theme/wardrobe";
import type { Level, Script } from "./messages";

export interface Plan {
  level: Level;
  /** Those that need nothing to be drawn for them (ready.ts). */
  ready: Omit<Effects, "own">;
  scripts: Script[];
}

/** How much the display and whoever looks at it want. */
export type Wanted = Level | "none";

/** What the effects did, of one version of each theme. */
const all = new Map<string, { known: Known; version: string }>();

export function knownOf({ use, whole }: Outfit): Known {
  const version = whole.effects?.version ?? "";
  const had = all.get(use);
  if (had?.version === version) return had.known;
  const known = new Known();
  all.set(use, { known, version });
  return known;
}

export function planOf(outfit: Outfit, wanted: Wanted): Plan | undefined {
  const { effects, files } = outfit.whole;
  if (!effects || wanted === "none" || effects.off === "all") return undefined;
  const off = new Set<string>([...(effects.off ?? []), ...knownOf(outfit).stopped.keys()]);
  const { own = [], ...all } = effects.made;
  const ready = Object.fromEntries(Object.entries(all).filter(([name]) => !off.has(name))) as typeof all;
  const scripts = (own as OwnEffect[]).flatMap(({ name, file, layer, calm }): Script[] => {
    const source = Object.hasOwn(files.effects, file) ? files.effects[file] : undefined;
    const isLeft = source === undefined || off.has(name) || (wanted === "calm" && calm === false);
    return isLeft ? [] : [{ name, layer, source }];
  });
  // One that moves a card is no calm one.
  const { glitch: _, flicker: __, ...still } = ready;
  return { level: wanted, ready: wanted === "calm" ? still : ready, scripts };
}

// Which effects a page has now: what the theme brings, without what the user switched off and what had to be stopped. Pure, but for the
// memory of what they did.
import type { Effects, OwnEffect } from "../../formats/types";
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

/** What the effects of a theme did, by their names. */
export interface Known {
  /** Those that stay off. */
  stopped: Set<string>;
  /** How often each had to rest, and until when, as performance.now() says it. */
  rests: Map<string, { times: number; until: number }>;
  /** When the worker was silent, and in whose turn. */
  silences: { name?: string; at: number }[];
}

/** For as long as the page is there, of one version of each theme: another theme for a while makes none of it good. */
const all = new Map<string, Known & { version: string }>();

export function knownOf({ use, whole }: Outfit): Known {
  const version = whole.effects?.version ?? "";
  let known = all.get(use);
  if (known?.version !== version) {
    known = { version, stopped: new Set(), rests: new Map(), silences: [] };
    all.set(use, known);
  }
  return known;
}

export function planOf(outfit: Outfit, wanted: Wanted): Plan | undefined {
  const { effects, files } = outfit.whole;
  if (!effects || wanted === "none" || effects.off === "all") return undefined;
  const off = new Set<string>([...(effects.off ?? []), ...knownOf(outfit).stopped]);
  const { own = [], ...ready } = effects.made;
  const scripts = (own as OwnEffect[]).flatMap(({ name, file, layer, calm }): Script[] => {
    const source = Object.hasOwn(files.effects, file) ? files.effects[file] : undefined;
    const isLeft = source === undefined || off.has(name) || (wanted === "calm" && calm === false);
    return isLeft ? [] : [{ name, layer, source }];
  });
  // One that moves a card is no calm one.
  const { glitch: _, flicker: __, ...still } = ready;
  return { level: wanted, ready: wanted === "calm" ? still : ready, scripts };
}

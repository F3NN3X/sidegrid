// The settings that belong to one source, and are changed where that source is, in Data sources: what the user calls it, whether it is
// offered, and what "Auto" and "near" mean. Pure.
import type { Settings } from "../../formats/types.ts";
import { orNone, put } from "./fields.ts";

/** Which of several parts of this PC is meant when a widget says Auto. */
export type Part = keyof NonNullable<Settings["pc"]>;
/** Those that have a control there, by their place in the settings. settings/rows.test.ts holds every setting to a place. */
export const AT_SOURCES = [
  "sources.names",
  "sources.hidden",
  "pc.cpu",
  "pc.gpu",
  "pc.adapter",
  "calendar.near",
  "energy.price",
  "energy.currency",
  "energy.sensor",
] as const;

/** Minutes, as the calendar takes them when nobody says (sidegrid-sources/src/calendar.rs). */
export const NEAR = 15;

const inSources = (doc: Settings, next: NonNullable<Settings["sources"]>) => put(doc, "sources", orNone(next));

/** Undefined: it is called what it came as. */
export const withSourceName = (doc: Settings, id: string, name: string | undefined): Settings =>
  inSources(doc, put(doc.sources ?? {}, "names", orNone(put(doc.sources?.names ?? {}, id, name))));

export function withHidden(doc: Settings, id: string, isHidden: boolean): Settings {
  const others = (doc.sources?.hidden ?? []).filter((one) => one !== id);
  const all = isHidden ? [...others, id] : others;
  return inSources(doc, put(doc.sources ?? {}, "hidden", all.length > 0 ? all : undefined));
}

/** Undefined: Sidegrid finds it by itself. */
export const withPart = (doc: Settings, part: Part, name: string | undefined): Settings =>
  put(doc, "pc", orNone(put(doc.pc ?? {}, part, name)));

export const withNear = (doc: Settings, minutes: number | undefined): Settings =>
  put(doc, "calendar", orNone(put(doc.calendar ?? {}, "near", minutes === NEAR ? undefined : minutes)));

type Energy = NonNullable<Settings["energy"]>;

/** Undefined: it isn't in the file, and the energy is counted or shown without it. */
export const withEnergy = <K extends keyof Energy>(doc: Settings, key: K, value: Energy[K] | undefined): Settings =>
  put(doc, "energy", orNone(put(doc.energy ?? {}, key, value)));

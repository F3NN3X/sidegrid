// What the middle can show: everything, one kind, what can be tidied up, or what has a tag.
import type { WireLibrary } from "../../formats/types.ts";
import type { IconName } from "../../ui/icon.tsx";
import type { File } from "./files.ts";

/** From here on a file counts as large, in bytes. */
const LARGE = 2_000_000;

export interface Group {
  id: string;
  title: string;
  icon: IconName;
  has: (file: File) => boolean;
  /** What is said when there is none. */
  none: string;
}

const kind = (id: File["kind"], title: string, icon: IconName, none: string): Group => ({
  id,
  title,
  icon,
  has: (file) => file.kind === id,
  none,
});

export const ALL: Group = { id: "all", title: "All files", icon: "library", has: () => true, none: "" };
export const KINDS: Group[] = [
  kind("picture", "Pictures", "image", "PNG, JPEG and WebP: backgrounds, photos, logos."),
  kind("video", "Videos", "film", "MP4 and WebM, up to 70 MB."),
  kind("icon", "Icons", "shapes", "SVG: they stay sharp in any size."),
  kind("font", "Fonts", "font", "WOFF2, TTF and OTF, and those you get from Google in Theme."),
];
/** What nothing can show. It is only listed when there is any. */
export const OTHER = kind("other", "Can't be used", "alert", "");
export const TIDY: Group[] = [
  {
    id: "unused",
    title: "Not used",
    icon: "check",
    has: ({ uses }) => uses.length === 0,
    none: "Something uses every file you have.",
  },
  {
    id: "large",
    title: "Large",
    icon: "upload",
    has: ({ bytes }) => bytes >= LARGE,
    none: "No file is larger than 2 MB.",
  },
  {
    id: "same",
    title: "The same",
    icon: "copy",
    has: ({ same }) => same !== undefined,
    none: "No two files are the same.",
  },
];

const byName = (a: File, b: File) => a.name.localeCompare(b.name, undefined, { numeric: true });

/** The newest first. The large ones by their size, and the same ones beside each other. */
export function inOrder(group: string, files: File[]): File[] {
  const by: Record<string, (a: File, b: File) => number> = {
    large: (a, b) => b.bytes - a.bytes,
    same: (a, b) => (a.same ?? "").localeCompare(b.same ?? ""),
  };
  const newest = (a: File, b: File) => (b.changed ?? "").localeCompare(a.changed ?? "") || byName(a, b);
  return [...files].sort((a, b) => by[group]?.(a, b) || newest(a, b));
}

/** Of files that are the same, all but one: one that is used stays, or else the oldest. */
export function extra(files: File[]): File[] {
  const stays = new Map<string, File>();
  const isBetter = (a: File, b: File) =>
    b.uses.length - a.uses.length || (a.changed ?? "").localeCompare(b.changed ?? "") || byName(a, b);
  for (const file of files) {
    const before = file.same && stays.get(file.same);
    if (file.same && (!before || isBetter(file, before) < 0)) stays.set(file.same, file);
  }
  return files.filter((file) => file.same && file.version && stays.get(file.same) !== file);
}

export type Unsure = WireLibrary["unsure"];

import type { WireLibraryUse } from "../../formats/types.ts";
import type { File } from "./files.ts";

export type Use = WireLibraryUse;

export const count = (number: number, one: string, more = `${one}s`) => `${number} ${number === 1 ? one : more}`;

export function sizeOf(bytes: number): string {
  if (bytes < 1000) return `${bytes} B`;
  const [value, unit] = bytes < 1_000_000 ? [bytes / 1000, "KB"] : [bytes / 1_000_000, "MB"];
  return `${value.toFixed(value < 10 ? 1 : 0)} ${unit}`;
}

export const KINDS: Record<File["kind"], string> = {
  picture: "Picture",
  icon: "Icon",
  video: "Video",
  font: "Font",
  other: "File",
};

/** Such as "Picture, 1920 × 1080". */
export function kindOf({ kind, width, height }: File): string {
  return width && height ? `${KINDS[kind]}, ${width} × ${height}` : KINDS[kind];
}

const listed = new Intl.ListFormat("en", { type: "conjunction" });

/** What uses a file, and where in it. `themes`: what each theme is called. */
export function placeOf(use: Use, themes: (name: string) => string | undefined): { title: string; where?: string } {
  const own = use.title ?? use.id ?? "";
  switch (use.kind) {
    case "screens": {
      const pages = [...new Set(use.pages ?? [])];
      const where = [...(use.everywhere ? ["every page"] : []), ...pages];
      return { title: use.template ? `${own} (a template)` : own, where: listed.format(where) };
    }
    case "widgets":
      return { title: own, where: "a widget of yours" };
    case "themes":
      return { title: own, where: "a theme of yours" };
    case "changes":
      return { title: themes(own) ?? own, where: "what you changed in this theme" };
    case "alerts":
      return use.id ? { title: own, where: "an alert" } : { title: "How alerts look" };
    case "displays":
      return { title: "The displays" };
    case "settings":
      return { title: "The settings" };
    case "connections":
      return { title: "The connections" };
    // The server can be newer than this window.
    default:
      return { title: own || "Something else of yours" };
  }
}

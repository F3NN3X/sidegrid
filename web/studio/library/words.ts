import type { File } from "./files.ts";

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
export function kindOf({ kind, width, height, font }: File): string {
  if (font && font.faces.length > 1) return `Font, ${font.faces.length} weights`;
  return width && height ? `${KINDS[kind]}, ${width} × ${height}` : KINDS[kind];
}

import { say } from "./messages.tsx";

/** What the browser saves is a file of the user's from then on. Whether it gets there only the browser knows. */
export function saveAs(name: string, bytes: Blob) {
  const link = document.createElement("a");
  link.href = URL.createObjectURL(bytes);
  link.download = name;
  link.click();
  say(`Download started: ${name}.`);
  // It has read it by then.
  setTimeout(() => URL.revokeObjectURL(link.href), 60_000);
}

/** How large a file is. */
export function inWords(bytes: number): string {
  const [kb, mb, gb] = [bytes / 1024, bytes / 1024 ** 2, bytes / 1024 ** 3];
  if (gb >= 1) return `${gb.toFixed(1)} GB`;
  return mb >= 1 ? `${mb.toFixed(1)} MB` : `${Math.max(1, Math.round(kb))} KB`;
}

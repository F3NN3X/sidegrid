// The fonts in the user's library, and what comes into it from here.
import { useCallback, useEffect, useState } from "react";
import type { WireAddedFile, WireLibrary, WireLibraryFile } from "../../../formats/types.ts";
import { ask, send, whyNot } from "../../server.ts";
import { GONE } from "../picture/mine.ts";

export const MINE = "mine/";

/** A font of the library, with all its files. */
export interface OwnFont {
  /** What a screen or a theme names it by. */
  id: string;
  title: string;
  about: NonNullable<WireLibraryFile["font"]>;
}

export const idOf = (file: string) => file.replace(/\.woff2$/i, "");

async function read(): Promise<WireLibraryFile[] | string> {
  try {
    const answer = await ask("/api/library");
    return answer.ok ? ((await answer.json()) as WireLibrary).files : await whyNot(answer);
  } catch {
    return GONE;
  }
}

const fontsOf = (files: WireLibraryFile[]): OwnFont[] =>
  apart(
    files.flatMap(({ name, font, problem }) =>
      font && !problem ? [{ id: idOf(name), title: font.family || idOf(name), about: font }] : [],
    ),
  ).sort((a, b) => a.title.localeCompare(b.title));

/** Such as two of the same name that aren't as wide: each says its file too. */
const apart = (fonts: OwnFont[]) =>
  fonts.map((one) => {
    const isAlone = fonts.every(({ id, title }) => id === one.id || title !== one.title);
    return isAlone || one.about.google ? one : { ...one, title: `${one.title} (${one.id})` };
  });

/** The one that this names: by any of its files. */
export const fontBy = (fonts: OwnFont[] | undefined, id: string) =>
  fonts?.find(({ about }) => about.faces.some(({ file }) => idOf(file).toLowerCase() === id.toLowerCase()));

export interface Mine {
  fonts?: OwnFont[];
  why?: string;
}

/** `again` reads it once more, and gives what there is. With another `of` it is read anew, and nothing is known until then. */
export function useFonts(of?: string): Mine & { again: () => Promise<Mine> } {
  const [{ mine, by }, setMine] = useState<{ mine: Mine; by?: string }>({ mine: {} });
  const again = useCallback(async () => {
    const files = await read();
    const mine = typeof files === "string" ? { why: files } : { fonts: fontsOf(files) };
    setMine({ mine, by: of });
    return mine;
  }, [of]);
  useEffect(() => void again(), [again]);
  return { ...(by === of ? mine : {}), again };
}

/** Has a font from Google in the library: the server fetches it, once. By what it is named then, or why it isn't there. */
export async function fetchFont(google: string): Promise<{ id: string; had: boolean } | string> {
  try {
    const answer = await send("POST", "/api/fonts", { google });
    if (!answer.ok) return await whyNot(answer);
    const { name, had } = (await answer.json()) as WireAddedFile;
    return { id: idOf(name), had };
  } catch {
    return GONE;
  }
}

/** Throws those away that were only fetched to be tried, as long as nothing uses them. */
export async function discard(ids: string[]) {
  const files = ids.length > 0 ? await read() : [];
  if (typeof files === "string") return;
  for (const { name, version, uses } of files) {
    if (!version || uses.length > 0 || !ids.includes(idOf(name))) continue;
    const headers = { "If-Match": `"${version}"` };
    await ask(`/api/library/${encodeURIComponent(name)}`, { method: "DELETE", headers }).catch(() => undefined);
  }
}

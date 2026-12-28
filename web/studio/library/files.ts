// What is in the library, as the server lists it. It is read again when a document or the window's turn says that it can be another one:
// what uses a file is in the documents, and files can be put there by hand.
import { useEffect } from "react";
import type { WireLibrary, WireLibraryFile } from "../../formats/types.ts";
import { onAgain, theLive } from "../live.ts";
import { ask, onServer, whyNot } from "../server.ts";
import { held } from "./kept.ts";

export type File = WireLibraryFile;

export const library = held<{ now?: WireLibrary; why?: string }>({});
let last = 0;

export async function readAgain(): Promise<void> {
  const mine = ++last;
  try {
    const answer = await ask("/api/library");
    const next = answer.ok ? { now: (await answer.json()) as WireLibrary } : { why: await whyNot(answer) };
    if (mine === last) library.set({ now: library.get().now, ...next });
  } catch {
    if (mine === last) library.set({ ...library.get(), why: "Server not responding. Check that Sidegrid is running." });
  }
}

/** Milliseconds in which more is waited for: a slider in another window saves many times a second. */
const SOON = 500;

/** The library, and why it can't be read now. */
export function useLibrary() {
  useEffect(() => {
    let timer: ReturnType<typeof setTimeout> | undefined;
    const soon = () => {
      clearTimeout(timer);
      timer = setTimeout(readAgain, SOON);
    };
    const now = () => void readAgain();
    const ends = [onServer(now), onAgain(now), theLive().on("files", soon), theLive().on("restored", soon)];
    window.addEventListener("focus", soon);
    return () => {
      clearTimeout(timer);
      window.removeEventListener("focus", soon);
      for (const end of ends) end();
    };
  }, []);
  return library.use();
}

export const fileOf = (name: string) => library.get().now?.files.find((file) => file.name === name);

/** Where the server has it. */
export const pathOf = (name: string, more = "") => `/api/library/${encodeURIComponent(name)}${more}`;

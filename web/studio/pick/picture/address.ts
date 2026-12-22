// A picture from the internet. The server fetches only what a saved screen names: so it is saved first, and taken back when it can't be had.
import type { WireFinding } from "../../../formats/types.ts";
import { sentence } from "../../draw/saved.tsx";
import type { Made } from "../../files/document.ts";
import { ask, whyNot } from "../../server.ts";
import { GONE } from "./mine.ts";

const isAddress = (picture: string) => /^https?:/i.test(picture);

/** Why the server hasn't got it, in its words. Undefined: it has. */
async function whyMissing(address: string, stop: AbortSignal): Promise<string | undefined> {
  try {
    const answer = await ask(`/api/outside-picture?${new URLSearchParams({ address })}`, { signal: stop });
    if (!answer.ok) return await whyNot(answer);
    await answer.body?.cancel();
    return undefined;
  } catch {
    return GONE;
  }
}

/** What the checker says is wrong with a picture. */
export function wrongWith(findings: readonly WireFinding[]): string | undefined {
  const found = findings.find(({ level, at }) => level === "error" && /(^|\.)picture$/.test(at));
  return found && sentence(found.problem);
}

/**
 * `made` put this picture in its document. Undefined: it can be shown. Else why not, and then that is taken back. So it is at once when
 * nobody waits for it any more.
 */
export async function settled(
  picture: string,
  made: Made | undefined,
  stop: AbortSignal,
  wrong: () => string | undefined = () => undefined,
) {
  if (!isAddress(picture)) return undefined;
  const takeBack = () => made?.takeBack();
  stop.addEventListener("abort", takeBack);
  const isSaved = (await made?.save()) ?? true;
  const why = isSaved
    ? await whyMissing(picture, stop)
    : (wrong() ?? "This can't be saved now, and what isn't saved can't be fetched.");
  stop.removeEventListener("abort", takeBack);
  if (why === undefined || stop.aborted) return why;
  takeBack();
  await made?.save();
  return why;
}

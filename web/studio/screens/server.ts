// What the server does with whole screens: makes one, copies it, and what else only a screen has.
import type { Screen } from "../../formats/types.ts";
import * as whole from "../files/whole.ts";
import { GONE, pathOf, whyNot } from "../files/whole.ts";
import { ask, send } from "../server.ts";

export { GONE, LONGEST, MINE } from "../files/whole.ts";

const done = async (asked: Promise<Response>) => (await whyNot(asked))?.say;

/** A name for the folder, made from the title, that no other one has. */
export const idFor = (title: string, taken: ReadonlySet<string>) => whole.idFor(title, taken, "screen");

type Size = Screen["size"];

/** Cells about as wide as a display is: 12 side by side, and 6 on one that stands. */
function gridFor({ width, height }: Size): Screen["grid"] {
  const columns = width > height ? 12 : 6;
  const rows = 2 * Math.round((columns * height * 16) / (width * 9 * 2));
  return { columns, rows: Math.min(96, Math.max(2, rows)), gap: 8, pad: 8 };
}

const empty = (title: string, size: Size): Screen => ({
  format: 1,
  title,
  size,
  grid: gridFor(size),
  theme: "sidegrid/classic",
  pages: [{ id: "main", title: "Main", icon: "home", cards: [] }],
});

export const copy = (id: string, from: string, title: string) => whole.copy("screens", id, { from, title });

/** An empty one of this size. Why there is none, or undefined: it is there. */
export async function makeEmpty(id: string, title: string, size: Size, onAway: () => void) {
  const headers = { "content-type": "application/json", "If-None-Match": "*" };
  const not = await whyNot(
    ask(pathOf("screens", id), { method: "PUT", headers, body: JSON.stringify(empty(title, size)) }),
  );
  if (not?.code !== GONE) return not?.say;
  onAway();
  // It can be there although no answer came. Then it is done, and a second one would be too many.
  return (await versionWhenBack(id)) === undefined ? "The server didn't get it. Try again." : undefined;
}

export const versionOf = (id: string) => whole.versionOf("screens", id);
export const versionWhenBack = (id: string) => whole.versionWhenBack("screens", id);
export const throwAway = (id: string, version: string) => whole.throwAway("screens", id, version);
export const sendAway = (path: string) => done(ask(path, { method: "DELETE" }));
/** Whatever somebody had it show for now, it shows its own screen again. */
export const showOwn = (display: string) => done(send("POST", "/api/control", { display, own: true }));

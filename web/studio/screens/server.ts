// What the server does with whole screens: makes one, copies it, and what else only a screen has.
import type { Screen } from "../../formats/types.ts";
import * as whole from "../files/whole.ts";
import { pathOf, whyNot } from "../files/whole.ts";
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

/** Without a size it has that of the one it is made from. */
export const copy = (id: string, from: string, title: string, size?: Size) =>
  whole.copy("screens", id, { from, title, size });

/** A new one of this size: empty, or a copy of `from` with everything it has. */
export const make = (id: string, title: string, size: Size, from?: string) =>
  from
    ? copy(id, from, title, size)
    : whyNot(
        ask(pathOf("screens", id), {
          method: "PUT",
          headers: { "content-type": "application/json", "If-None-Match": "*" },
          body: JSON.stringify(empty(title, size)),
        }),
      );

export const versionOf = (id: string) => whole.versionOf("screens", id);
export const versionWhenBack = (id: string) => whole.versionWhenBack("screens", id);
export const throwAway = (id: string, version: string) => whole.throwAway("screens", id, version);
export const sendAway = (path: string) => done(ask(path, { method: "DELETE" }));
/** Whatever somebody had it show for now, it shows its own screen again. */
export const showOwn = (display: string) => done(send("POST", "/api/control", { display, own: true }));

// What the server does with whole screens: copies one, throws it away, and what else only a screen has.
import * as whole from "../files/whole.ts";
import { whyNot } from "../files/whole.ts";
import { ask, send } from "../server.ts";

export { GONE, LONGEST, MINE } from "../files/whole.ts";

const done = async (asked: Promise<Response>) => (await whyNot(asked))?.say;

/** A name for the folder, made from the title, that no other one has. */
export const idFor = (title: string, taken: ReadonlySet<string>) => whole.idFor(title, taken, "screen");

export const copy = (id: string, from: string, title: string) => whole.copy("screens", id, { from, title });

export const versionOf = (id: string) => whole.versionOf("screens", id);
export const versionWhenBack = (id: string) => whole.versionWhenBack("screens", id);
export const throwAway = (id: string, version: string) => whole.throwAway("screens", id, version);
export const sendAway = (path: string) => done(ask(path, { method: "DELETE" }));
/** Whatever somebody had it show for now, it shows its own screen again. */
export const showOwn = (display: string) => done(send("POST", "/api/control", { display, own: true }));

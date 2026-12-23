// What the server does with whole screens: copies one, and what else only a screen has.
import * as whole from "../files/whole.ts";
import { whyNot } from "../files/whole.ts";
import { ask, send } from "../server.ts";

export { LONGEST, MINE } from "../files/whole.ts";

const done = async (asked: Promise<Response>) => (await whyNot(asked))?.say;

/** A name for the folder, made from the title, that no other one has. */
export const idFor = (title: string, taken: ReadonlySet<string>) => whole.idFor(title, taken, "screen");

export const copy = (id: string, from: string, title: string) => whole.copy("screens", id, { from, title });

export const sendAway = (path: string) => done(ask(path, { method: "DELETE" }));
/** Whether a remote may read values. */
export const letRead = (id: string, reads: boolean) => done(send("PUT", `/api/remotes/${id}`, { reads }));
/** Which screen a display shows, as another PC says it. None: the one for displays without their own. */
export const giveScreen = (display: string, screen: string | undefined) =>
  done(send("PUT", `/api/displays/${encodeURIComponent(display)}/screen`, { screen }));
/** Whatever somebody had it show for now, it shows its own screen again. */
export const showOwn = (display: string) => done(send("POST", "/api/control", { display, own: true }));

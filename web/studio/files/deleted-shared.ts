// Deletes a shared part. Every widget that has it keeps what it showed, as parts of its own, and gets the shared one again when it is taken
// back.
import type { Piece } from "../../formats/types.ts";
import { type Around, docsOf } from "../draw/around.ts";
import { NOT_THERE } from "../server.ts";
import { leaveCopies } from "./copies.ts";
import { keepFor, OTHER, remove } from "./deleted.ts";
import { idOf, saved } from "./own.ts";
import { files } from "./use.ts";
import { MINE, versionOf } from "./whole.ts";

/** Why it isn't deleted, or undefined when it is. Then nothing of it was changed. */
export async function removeShared(id: string, title: string, around: Around): Promise<string | undefined> {
  const listed = docsOf(around.pieces);
  // Nothing can be left of one that can't be read, which the user was told. What has it misses it already.
  if (!listed[id]) return remove("pieces", MINE + id, title, around);
  const calledOf = (name: string) => around.widgets.get(MINE + name)?.doc?.title ?? name;
  // Nobody can tell whether one that can't be read has it, and then it would miss it.
  const broken = [...around.widgets].find(([name, { doc }]) => name.startsWith(MINE) && !doc)?.[0];
  if (broken)
    return `Couldn't delete ${title}, because the widget ${idOf(broken)} can't be read and may use it. Repair or delete that widget first.`;
  // The list hears of a change a moment later. What is deleted is the file, so that is what the widgets get.
  const waits = await saved(MINE + id, "pieces");
  if (waits) return `Couldn't delete ${title}. ${waits}`;
  const now = await versionOf("pieces", id);
  if (now.why !== undefined) return `Couldn't delete ${title}. ${now.why}`;
  if (now.version !== undefined && !now.doc) return `Couldn't delete ${title}. ${NOT_THERE}`;
  // Without a file it was deleted elsewhere just now.
  const piece = (now.doc as Piece | undefined) ?? listed[id];
  const pieces = { ...listed, [id]: piece };
  const used = (around.usedIn[id] ?? []).map(idOf);
  const copies = await leaveCopies({ files, id, title, pieces, used, calledOf });
  if ("why" in copies) return copies.why;
  const why = await remove("pieces", MINE + id, title, around, now.version, copies);
  if (why) {
    await copies.takeBack();
    copies.drop();
    return why === OTHER ? `Couldn't delete ${title}, because it was changed elsewhere just now. Try again.` : why;
  }
  // A widget that was deleted before can still come back.
  keepFor(id, piece);
  return undefined;
}

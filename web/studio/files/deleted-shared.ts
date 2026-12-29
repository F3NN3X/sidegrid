// Deletes a shared part. Every widget that has it keeps what it showed, as parts of its own, and gets the shared one again when it is taken
// back.
import type { Widget } from "../../formats/types.ts";
import { type Around, docsOf } from "../draw/around.ts";
import { without } from "../pick/part/shared.ts";
import { remove } from "./deleted.ts";
import type { Doc, Made } from "./document.ts";
import { idOf } from "./own.ts";
import { settled } from "./settled.ts";
import { files } from "./use.ts";
import { MINE } from "./whole.ts";

/** Why it isn't deleted, or undefined when it is. Then nothing of it was changed. */
export async function removeShared(id: string, title: string, around: Around): Promise<string | undefined> {
  const pieces = docsOf(around.pieces);
  const changed: { file: Doc<Widget>; made: Made; stop: () => void }[] = [];
  const others = {
    async takeBack() {
      for (const { made } of changed) made.takeBack();
      await Promise.all(changed.map(({ file }) => file.flush()));
    },
    drop() {
      for (const { stop } of changed) stop();
    },
  };
  const undo = async (why: string) => {
    await others.takeBack();
    others.drop();
    return why;
  };
  for (const name of around.usedIn[id] ?? []) {
    const file = files.open("widgets", idOf(name));
    // As long as somebody listens it knows its steps back.
    const stop = file.listen(() => {});
    const { doc } = await settled(file, { waits: () => false });
    if (!doc) {
      stop();
      const called = around.widgets.get(name)?.doc?.title ?? idOf(name);
      return undo(`Couldn't delete ${title}, because ${called} uses it and can't be changed now.`);
    }
    const made = file.change((widget) => without(widget, id, pieces), { isWhole: true });
    changed.push({ file, made, stop });
    if (!(await made.save()))
      return undo(`Couldn't delete ${title}, because ${doc.title} uses it and can't be saved now.`);
  }
  const why = await remove("pieces", MINE + id, title, around, others);
  return why && undo(why);
}

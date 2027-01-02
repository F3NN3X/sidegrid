// What widgets keep of a shared part that goes: a copy of it, as parts of their own. All of them get one, or none does.
import { type Pieces, sharedIn } from "../../engine/piece.ts";
import type { Piece, Widget } from "../../formats/types.ts";
import { without } from "../pick/part/shared.ts";
import type { Doc, Made } from "./document.ts";
import type { Files } from "./files.ts";
import { settled } from "./settled.ts";

export interface Copies {
  /** The shared one is there again. Gives the titles of the widgets that keep their copy all the same. */
  takeBack: () => Promise<string[]>;
  drop: () => void;
}

interface Asked {
  files: Files;
  /** The shared part. */
  id: string;
  title: string;
  pieces: Pieces;
  /** The widgets that have it, by the ids of their files. */
  used: readonly string[];
  calledOf: (id: string) => string;
}

const has = (widget: Widget | undefined, id: string) => widget !== undefined && sharedIn(widget).includes(id);
const never = { waits: () => false };

/**
 * The document as its file is now. One that nobody looks at here hears of nothing as long as it knows its steps back, and what was done just
 * now can still be on its way to this window.
 */
async function asItIs<T extends object>(file: Doc<T>): Promise<T | undefined> {
  // No file ever has this version, so it is read again.
  file.told("?");
  await file.flush();
  return (await settled(file, never)).doc;
}

/** The shared part as its file is now. The list of them hears of a change a moment later, and a copy would be without it. */
export async function sharedNow(files: Files, id: string): Promise<Piece | undefined> {
  const file = files.open("pieces", id);
  const stop = file.listen(() => {});
  const doc = await asItIs(file);
  stop();
  return doc;
}

/** Gives each of them its copy. `why`: one can't have it, and then nothing was changed. */
export async function leaveCopies(asked: Asked): Promise<Copies | { why: string }> {
  const { files, id, title, pieces, used, calledOf } = asked;
  const changed: { file: Doc<Widget>; made: Made; stop: () => void }[] = [];
  const copies: Copies = {
    async takeBack() {
      for (const { made } of changed) made.takeBack();
      const isSaved = await Promise.all(changed.map(({ file }) => file.flush()));
      return changed.flatMap(({ file }, i) => {
        const { doc } = file.state();
        return doc && !(isSaved[i] && has(doc, id)) ? [doc.title] : [];
      });
    },
    drop() {
      for (const { stop } of changed) stop();
    },
  };
  const not = async (why: string) => {
    await copies.takeBack();
    copies.drop();
    return { why: `Couldn't delete ${title}, because ${why}` };
  };
  for (const name of used) {
    const file = files.open("widgets", name);
    // As long as somebody listens it knows its steps back.
    const stop = file.listen(() => {});
    const doc = await asItIs(file);
    // It was deleted, and this window hasn't heard yet. Should it come back, it gets its copy then.
    if (file.state().is === "missing") {
      stop();
      continue;
    }
    if (!doc) {
      stop();
      return not(`${calledOf(name)} uses it and can't be changed now.`);
    }
    const made = file.change((widget) => without(widget, id, pieces), { isWhole: true });
    changed.push({ file, made, stop });
    if (has(file.state().doc, id))
      return not(`${doc.title} doesn't say everything that it needs. Open that widget and fill it in first.`);
    if (!(await made.save())) return not(`${doc.title} uses it and can't be saved now.`);
    // Somebody can have put it in there meanwhile.
    if (has(file.state().doc, id)) return not(`${doc.title} was changed elsewhere just now. Try again.`);
  }
  return copies;
}

/** The same for a widget that is there again after shared parts of it went. Whether it has a copy of each. */
export async function giveCopies(files: Files, name: string, gone: Pieces): Promise<boolean> {
  const ids = Object.keys(gone);
  if (ids.length === 0) return true;
  const file = files.open("widgets", name);
  const stop = file.listen(() => {});
  try {
    if (!(await asItIs(file))) return false;
    const made = file.change((widget) => ids.reduce((now, id) => without(now, id, gone), widget), { isWhole: true });
    return (await made.save()) && !ids.some((id) => has(file.state().doc, id));
  } finally {
    stop();
  }
}

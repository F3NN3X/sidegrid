// Deletes a theme of the user's own and takes it back, in Theme and in the Library.
import { type ReactNode, useState } from "react";
import { Note } from "../../../ui/note.tsx";
import { type Around, withScreensNow } from "../../draw/around.ts";
import { asUse, placesOfTheme, unsureOf } from "../../draw/used.ts";
import { askedAbout, type Deleted, forget, OTHER, remove, takeBack, useDeleted } from "../../files/deleted.ts";
import { saved } from "../../files/own.ts";
import { DeletedNotes } from "../../frame/deleted-notes.tsx";
import { say } from "../../frame/messages.tsx";
import { ask } from "../../server.ts";
import styles from "./delete.module.css";
import { DeleteQuestion } from "./question.tsx";

interface Asked {
  name: string;
  title: string;
  /** What there was when the user was asked. */
  seen: Around;
  isChanged: boolean;
  /** The one that is there then. */
  version?: string;
}

/** What a file of changes has when nothing is changed. */
const NOTHING = ["format", "theme", "version"];

/** Whether the user changed something in it. When nobody can say, deleting it says why not. */
async function isChanged(name: string): Promise<boolean> {
  await saved(name, "changes");
  const answer = await ask(`/api/files/changes/${encodeURIComponent(name)}`).catch(() => undefined);
  if (!answer?.ok) return false;
  return Object.keys((await answer.json()) as object).some((key) => !NOTHING.includes(key));
}

/** `notes`: why one isn't deleted or isn't back, and those that can be taken back. */
export function useThemeDeletion(onDeleted?: (name: string) => void): {
  remove: (name: string, title: string, around: Around) => Promise<void>;
  question: ReactNode;
  notes: ReactNode;
} {
  const [asked, setAsked] = useState<Asked>();
  const [failed, setFailed] = useState<string>();
  const deleted = useDeleted("themes");
  const begin = async (name: string, title: string, around: Around, isSure = false) => {
    const [seen, changed] = await Promise.all([withScreensNow(around), isChanged(name)]);
    const now = await askedAbout("themes", name, around);
    // What nobody could read isn't asked about: the answer would be for whatever is there then.
    if (!seen || now.why) return setFailed(`Couldn't delete ${title}. ${now.why ?? "Check the server and try again."}`);
    const one = { name, title: now.title ?? title, seen, isChanged: changed, version: now.version };
    if (isSure || changed || placesOfTheme(seen, name).length > 0 || unsureOf(seen).length > 0) setAsked(one);
    else await run(one);
  };
  const run = async ({ name, title, seen, version }: Asked) => {
    setAsked(undefined);
    const why = await remove("themes", name, title, seen, version);
    // Another window saved it since: the user is asked about that one.
    if (why === OTHER) return begin(name, title, seen, true);
    setFailed(why);
    if (!why) onDeleted?.(name);
  };
  const back = async (one: Deleted) => {
    const back = await takeBack(one);
    setFailed("why" in back ? back.why : undefined);
    if ("why" in back) return;
    if (back.isBeside)
      say(`${one.title} is back beside another of that name. Screens that wore it wear the other one.`);
    else say(`Restored ${one.title}.`);
  };
  return {
    remove: begin,
    question: asked && (
      <DeleteQuestion
        title={asked.title}
        around={asked.seen}
        uses={placesOfTheme(asked.seen, asked.name).map(asUse)}
        say="These screens will use Classic until you restore this theme."
        more={asked.isChanged ? "Deleting the theme also removes your edits. Undo restores both." : undefined}
        onYes={() => void run(asked)}
        onNo={() => setAsked(undefined)}
      />
    ),
    notes: (failed || deleted.length > 0) && (
      <div className={styles.notes}>
        {failed && <Note kind="alert">{failed}</Note>}
        <DeletedNotes all={deleted} onBack={(one) => void back(one)} onClose={forget} />
      </div>
    ),
  };
}

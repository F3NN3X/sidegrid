// Deletes a theme of the user's own and takes it back, in Theme and in the Library.
import { type ReactNode, useState } from "react";
import { Note } from "../../../ui/note.tsx";
import { type Around, withScreensNow } from "../../draw/around.ts";
import { asUse, placesOfTheme, unsureOf } from "../../draw/used.ts";
import { type Deleted, forget, remove, takeBack, useDeleted } from "../../files/deleted.ts";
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
  const run = async ({ name, title, seen }: Asked) => {
    setAsked(undefined);
    const why = await remove("themes", name, title, seen);
    setFailed(why);
    if (!why) onDeleted?.(name);
  };
  const back = async (one: Deleted) => {
    const back = await takeBack(one);
    setFailed("why" in back ? back.why : undefined);
    if ("why" in back) return;
    if (back.isBeside)
      say(`${one.title} is back beside another of that name. Screens that wore it wear the other one.`);
    else say(`${one.title} is back.`);
  };
  return {
    remove: async (name, title, around) => {
      const [seen, changed] = await Promise.all([withScreensNow(around), isChanged(name)]);
      if (!seen) return setFailed(`${title} isn't deleted. The server doesn't answer.`);
      const one = { name, title, seen, isChanged: changed };
      if (changed || placesOfTheme(seen, name).length > 0 || unsureOf(seen).length > 0) setAsked(one);
      else await run(one);
    },
    question: asked && (
      <DeleteQuestion
        title={asked.title}
        around={asked.seen}
        uses={placesOfTheme(asked.seen, asked.name).map(asUse)}
        say="These wear it. They are drawn in Classic, here and on the displays, until it is back or you choose another theme."
        more={asked.isChanged ? "What you changed in it goes too, and comes back with it." : undefined}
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

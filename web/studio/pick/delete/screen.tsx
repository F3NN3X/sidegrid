// Deletes a screen or a template of the user's own and takes it back, in Screens and in the Library.
import { type ReactNode, useState } from "react";
import type { Displays } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { Dialog } from "../../../ui/dialog.tsx";
import type { Around } from "../../draw/around.ts";
import type { Deleted } from "../../files/deleted.ts";
import { deleteScreen, namedBy, type Own, shownOf, takeScreenBack } from "../../files/deleted-screens.ts";
import { files, useFile } from "../../files/use.ts";
import { MINE } from "../../files/whole.ts";
import { useDisplays } from "../../frame/displays.ts";

/** What is to be known before a screen is deleted. */
interface Asked {
  own: Own;
  /** The titles of what names it. */
  screens: string[];
  alerts: string[];
  /** Its last edits have mistakes, so they aren't saved. */
  isRefused: boolean;
}

interface Props {
  /** Why it isn't done, or what isn't known yet. */
  onSaid: (why: string) => void;
  /** It is on its way, and this says how it went: why not, or undefined. `done`: what to say when it is done. */
  act: (doing: Promise<string | undefined>, done: string) => unknown;
  /** The user has said yes. */
  onGoing?: (id: string) => void;
}

export function useScreenDeletion({ onSaid, act, onGoing }: Props): {
  remove: (one: Own, around: Around) => Promise<void>;
  takeBack: (one: Deleted) => void;
  question: ReactNode;
} {
  const displays = useFile("displays");
  const settings = useFile("settings");
  const live = useDisplays();
  const [asked, setAsked] = useState<Asked>();
  const naming = { displays: displays.file, settings: settings.file };
  const usual = settings.doc?.screen;
  const shownOn = (id: string) =>
    Array.isArray(live) ? live.filter((one) => one.screen === `${MINE}${id}`).map(({ title }) => title) : [];
  const run = (one: Own) => {
    setAsked(undefined);
    onGoing?.(one.id);
    const onWait = () => onSaid(`Server disconnected. Check whether “${one.title}” was deleted after reconnecting.`);
    void act(deleteScreen(one, naming, onWait), `Deleted “${one.title}”.`);
  };
  return {
    remove: async (one, around) => {
      const waits = await files.save("screens", one.id);
      const isRefused = waits?.is === "refused";
      if (waits && !isRefused)
        return onSaid(`Couldn't delete “${one.title}” because its recent changes can't be saved now.`);
      const by = await namedBy(one.id, around);
      if (!by || !displays.doc || !settings.doc)
        return onSaid(`Server not responding. Try deleting “${one.title}” again later.`);
      const isShown = shownOn(one.id).length > 0 || shownOf(displays.doc, `${MINE}${one.id}`).length > 0;
      const isNamed = by.screens.length > 0 || by.alerts.length > 0;
      if (isShown || isNamed || isRefused || usual === `${MINE}${one.id}`) setAsked({ own: one, ...by, isRefused });
      else run(one);
    },
    takeBack: (one) => void act(takeScreenBack(one, naming), `Restored “${one.title}”.`),
    question: asked && displays.doc && (
      <Dialog
        title={`Delete “${asked.own.title}”?`}
        onClose={() => setAsked(undefined)}
        foot={
          <>
            <Button onClick={() => setAsked(undefined)}>Cancel</Button>
            <Button kind="bad" onClick={() => run(asked.own)}>
              Delete
            </Button>
          </>
        }
      >
        {wordsOf(asked, shownOn(asked.own.id), displays.doc, usual).map((words) => (
          <p key={words}>{words}</p>
        ))}
      </Dialog>
    ),
  };
}

/** What else changes when it is deleted. */
function wordsOf({ own, screens, alerts, isRefused }: Asked, shownOn: string[], displays: Displays, usual?: string) {
  const name = `${MINE}${own.id}`;
  const say = (one: string, more: string, count: number) => (count === 1 ? one : more);
  return [
    shownOn.length > 0
      ? `${shownOn.join(", ")} ${say("shows", "show", shownOn.length)} it now, and will show another screen then.`
      : usual === name
        ? "Displays using the default screen will switch to another screen."
        : shownOf(displays, name).length > 0 && "A display using this screen will switch to another one.",
    screens.length > 0 &&
      `${screens.join(", ")} ${say("opens", "open", screens.length)} it with a touch, which will do nothing then.`,
    alerts.length > 0 &&
      `${say("This alert names", "These alerts name", alerts.length)} it, and won't open it or show on it then: ${alerts.join(", ")}.`,
    isRefused && "Deleting this screen also discards unsaved changes containing errors.",
  ].filter((words) => words !== false);
}

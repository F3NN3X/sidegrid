import { useState } from "react";
import type { Screen } from "../../formats/types.ts";
import { Button } from "../../ui/button.tsx";
import { Dialog } from "../../ui/dialog.tsx";
import { Note } from "../../ui/note.tsx";
import { Tick } from "../../ui/switch.tsx";
import { placeOf, sentence } from "../draw/saved.tsx";
import type { Doc } from "../files/document.ts";
import { files } from "../files/use.ts";
import { choiceOf, isSame, listed, othersWith } from "./choice.ts";
import styles from "./dialogs.module.css";
import type { Theming } from "./editing.ts";

/** Milliseconds a screen is waited for. */
const LONG = 8000;

/** Whether it was read, and can be changed. */
function isRead(file: Doc<Screen>): Promise<boolean> {
  return new Promise((done) => {
    let end = () => {};
    const over = (is: boolean) => {
      clearTimeout(timer);
      end();
      done(is);
    };
    const timer = setTimeout(() => over(false), LONG);
    const look = () => {
      const { doc, is } = file.state();
      if (doc) over(true);
      else if (is === "missing" || is === "broken") over(false);
    };
    end = file.listen(look);
    look();
  });
}

/** One that couldn't be saved, and why. */
export interface Left {
  file: Doc<Screen>;
  why: string;
}

function whyOf({ is, why, findings, checked }: ReturnType<Doc<Screen>["state"]>): string {
  if (is === "gone") return "Server not responding. Check that Sidegrid is running.";
  const wrong = is === "refused" && findings.find(({ level }) => level === "error");
  if (!wrong) return why ?? "Couldn't save. Try again.";
  const place = checked && placeOf(wrong.at, checked).words;
  return `There is a mistake in it${place ? ` (${place})` : ""}, and it can't be saved before that is put right in Edit: ${sentence(wrong.problem)}`;
}

/** Saves these now, and gives those that couldn't be. */
export async function saveAll(screens: Doc<Screen>[]): Promise<Left[]> {
  const all = await Promise.all(
    screens.map(async (file) => ((await file.flush()) ? [] : [{ file, why: whyOf(file.state()) }])),
  );
  return all.flat();
}

interface Props {
  theming: Theming;
  /** Puts it on all of these and saves them. Gives those that couldn't be saved: they are as they were. */
  onPut: (screens: Doc<Screen>[]) => Promise<Left[]>;
  onClose: () => void;
}

/** Puts the theme that is on here, as it is here, on other screens of the user. */
export function Others({ theming: { id: own, around, choice, title }, onPut, onClose }: Props) {
  const [chosen, setChosen] = useState<string[]>([]);
  const [isBusy, setBusy] = useState(false);
  const [why, setWhy] = useState<string[]>([]);
  const others = [...around.screens.values()].flatMap(({ name, doc }) =>
    doc && name.startsWith("mine/") && name !== `mine/${own}` ? [{ id: name.slice("mine/".length), doc }] : [],
  );
  const put = async () => {
    setBusy(true);
    setWhy([]);
    // Each is held until all are saved: one that nobody shows is let go.
    const opened = chosen.map((id) => files.open("screens", id));
    const ends = opened.map((file) => file.listen(() => {}));
    const read = await Promise.all(opened.map(isRead));
    const lost = chosen.filter((_, i) => !read[i]);
    const titleOf = (id: string) => others.find((one) => one.id === id)?.doc.title ?? id;
    if (lost.length > 0)
      setWhy([`${listed(lost.map(titleOf))} can't be opened now, so nothing was changed. Try again, or leave it out.`]);
    else {
      const left = await onPut(opened);
      const whyNot = (id: string) => left.find(({ file }) => file === opened[chosen.indexOf(id)])?.why;
      const isOn = chosen.filter((id) => whyNot(id) === undefined).map(titleOf);
      const failed = chosen.filter((id) => whyNot(id) !== undefined);
      setChosen(failed);
      setWhy([
        ...(isOn.length > 0 && failed.length > 0 ? [`${title} is on ${listed(isOn)} now.`] : []),
        ...failed.map((id) => `${titleOf(id)} unchanged. ${whyNot(id)}`),
      ]);
    }
    for (const end of ends) end();
    setBusy(false);
  };
  return (
    <Dialog
      title="Apply to other screens"
      // What became of it is said here.
      onClose={() => isBusy || onClose()}
      foot={
        <>
          <Button disabled={isBusy} onClick={onClose}>
            Cancel
          </Button>
          <Button kind="main" disabled={chosen.length === 0 || isBusy} onClick={put}>
            {isBusy ? "Saving" : "Apply theme"}
          </Button>
        </>
      }
    >
      {others.length === 0 ? (
        <p>No other screens yet.</p>
      ) : (
        <>
          <p>{`These get ${title} with the palette and the options it has here. A background of their own stays.`}</p>
          <div className={styles.list}>
            {others.map(({ id, doc }) => {
              const isOn = isSame(choiceOf(doc.theme), choice);
              const pages = othersWith(doc, "");
              return (
                <Tick
                  key={id}
                  checked={isOn || chosen.includes(id)}
                  disabled={isOn}
                  onChange={({ target }) =>
                    setChosen((now) => (target.checked ? [...now, id] : now.filter((one) => one !== id)))
                  }
                >
                  {doc.title}
                  {isOn && <small>Uses these theme settings</small>}
                  {!isOn && pages.length > 0 && (
                    <small>{`${listed(pages)} ${pages.length === 1 ? "keeps its own theme" : "keep their own themes"}`}</small>
                  )}
                </Tick>
              );
            })}
          </div>
        </>
      )}
      {why.length > 0 && (
        <Note kind="alert">
          {why.map((line) => (
            <p key={line}>{line}</p>
          ))}
        </Note>
      )}
    </Dialog>
  );
}

import { type ComponentProps, useState } from "react";
import type { Program } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { Dialog } from "../../../ui/dialog.tsx";
import { Field, Text, useField } from "../../../ui/field.tsx";
import { Note } from "../../../ui/note.tsx";
import { troubleOf } from "../../files/trouble.ts";
import { useFile } from "../../files/use.ts";
import { useUnsaved } from "../../frame/unsaved.tsx";
import { Exact } from "./exact.tsx";
import { lookAt } from "./known.ts";
import { allowing, type Entry, newId } from "./list.ts";
import styles from "./program.module.css";

/** As schemas/settings.schema.json has it. */
const MOST = { title: 60, run: 1000, with: 40, all: 200 };

const Area = (props: ComponentProps<"textarea">) => (
  <textarea className={styles.area} spellCheck={false} rows={3} {...useField()} {...props} />
);

/** Each line is one, just as it is. Empty lines at the end are none. */
const argumentsOf = (typed: string) => (typed.trim() === "" ? [] : typed.replace(/\n+$/, "").split("\n"));
/** As Windows copies it, in quotes. */
const pathOf = (typed: string) => typed.trim().replace(/^"(.*)"$/, "$1");
const nameOf = (run: string) => /([^\\]+?)(\.[^.\\]*)?$/.exec(run)?.[1]?.slice(0, MOST.title) ?? "";

interface Props {
  /** The one of the list that is changed. Left out: a new one. */
  own?: Program;
  /** What it begins with. */
  from?: Pick<Entry, "title" | "run">;
  /** It is on the list now, under this id. */
  onAllowed: (id: string) => void;
  onClose: () => void;
}

/** What is started, whole, and the yes to it. The yes is for just this: with another file or other arguments it is asked again. */
export function ProgramForm({ own, from, onAllowed, onClose }: Props) {
  const { file, ...settings } = useFile("settings");
  const [path, setPath] = useState(own?.run ?? from?.run ?? "");
  const [typed, setTyped] = useState(own?.with?.join("\n") ?? "");
  const [why, setWhy] = useState<string>();
  const [isBusy, setBusy] = useState(false);
  /** It is shown whole, and waits for the yes. */
  const [isSeen, setSeen] = useState(false);
  const run = pathOf(path);
  /** Undefined: nobody has named it yet, so it is called what its file is. */
  const [named, setNamed] = useState(own?.title ?? from?.title.slice(0, MOST.title));
  const title = named ?? nameOf(run);
  const given = argumentsOf(typed);
  const isSame = own?.run === run && JSON.stringify(own.with ?? []) === JSON.stringify(given);
  const isAllowed = useUnsaved(
    "program",
    () =>
      path !== (own?.run ?? from?.run ?? "") ||
      typed !== (own?.with?.join("\n") ?? "") ||
      named !== (own?.title ?? from?.title.slice(0, MOST.title)),
  );
  const isFull = !own && (settings.doc?.safety?.approved?.length ?? 0) >= MOST.all;

  /** On to the yes, when this can be started at all. */
  const goOn = async () => {
    setWhy(undefined);
    if (given.length > MOST.with) return setWhy(`A program is given ${MOST.with} arguments at the most.`);
    setBusy(true);
    const wrong = await lookAt(run);
    setBusy(false);
    if (wrong) setWhy(wrong);
    else setSeen(true);
  };
  const allow = async () => {
    setWhy(undefined);
    setBusy(true);
    const id = own?.id ?? newId(title);
    const made = file.change(allowing(id, { title: title.trim(), run, with: given }));
    const isSaved = await made.save();
    setBusy(false);
    if (isSaved) {
      isAllowed();
      return onAllowed(id);
    }
    // Nobody is told of a yes that nothing knows of.
    const trouble = troubleOf(file.state());
    made.takeBack();
    setWhy(trouble ?? "It couldn't be saved, so it isn't allowed.");
  };
  if (isSeen)
    return (
      // Another dialog than the one before it, so the focus begins anew.
      <Dialog
        help="programs/starting-a-program"
        key="yes"
        title={`Allow ${title.trim()}?`}
        onClose={onClose}
        foot={
          <>
            <Button disabled={isBusy} onClick={() => setSeen(false)}>
              Back
            </Button>
            <Button kind="main" disabled={isBusy} onClick={() => void allow()}>
              Allow it
            </Button>
          </>
        }
      >
        <p>This is all of what is started, on this PC and as you, by whoever touches a key for it:</p>
        <Exact run={run} with={given} />
        <small className={styles.none}>
          No display can change any of it.
          {own && " What you allowed before doesn't count for this any more, and the keys that have it start this."}
        </small>
        {why && <Note kind="alert">{why}</Note>}
      </Dialog>
    );
  return (
    <Dialog
      help="programs/starting-a-program"
      key="what"
      title={own ? `Change ${own.title}` : "Allow a program"}
      onClose={onClose}
      foot={
        <>
          <Button onClick={onClose}>Cancel</Button>
          <Button
            kind="main"
            disabled={isBusy || isFull || !settings.doc || title.trim() === "" || run === ""}
            onClick={() => void (isSame ? allow() : goOn())}
          >
            {isSame ? "Save the name" : "Go on"}
          </Button>
        </>
      }
    >
      <Field
        label="The program"
        hint="A file that ends in .exe. In Windows, right-click it, choose Copy as path, and put that here."
      >
        <Text
          value={path}
          maxLength={MOST.run}
          placeholder="C:\Tools\program.exe"
          onChange={({ target }) => {
            setPath(target.value);
            setWhy(undefined);
          }}
        />
      </Field>
      <Field label="Name" hint="What it is called in your list.">
        <Text value={title} maxLength={MOST.title} onChange={({ target }) => setNamed(target.value)} />
      </Field>
      <Field
        label="Started with"
        hint="Nothing, or one argument on each line. Each is given as it stands there, spaces and quotes too."
      >
        <Area value={typed} onChange={({ target }) => setTyped(target.value)} />
      </Field>
      {isFull && (
        <Note kind="alert">There are {MOST.all} on your list, and that is all it holds. Remove one first.</Note>
      )}
      {why && <Note kind="alert">{why}</Note>}
    </Dialog>
  );
}

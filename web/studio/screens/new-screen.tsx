import { type FormEvent, useDeferredValue, useId, useMemo, useRef, useState } from "react";
import type { WireDisplay, WireValue } from "../../formats/types.ts";
import { Button } from "../../ui/button.tsx";
import { Choice } from "../../ui/choice.tsx";
import { Dialog } from "../../ui/dialog.tsx";
import { Field, Text } from "../../ui/field.tsx";
import { Note } from "../../ui/note.tsx";
import { arrange } from "../draw/arrange/arrange.ts";
import { makeNew, type Start } from "../draw/arrange/make.ts";
import { ArrangeNotes } from "../draw/arrange/notes.tsx";
import { awayWith, useOnItsWay } from "../files/on-its-way.ts";
import { go } from "../frame/address.ts";
import { say } from "../frame/messages.tsx";
import { useUnsaved } from "../frame/unsaved.tsx";
import { monitorsOf, Sizes, useMonitors, usualOf } from "../pick/screen/sizes.tsx";
import { Starts } from "../pick/screen/starts.tsx";
import styles from "./new-screen.module.css";
import { LONGEST } from "./server.ts";

interface Props {
  /** What a new one can be made from, by its name. */
  starts: Start[];
  widgets: Readonly<Record<string, unknown>>;
  /** What each value is. */
  known: readonly WireValue[];
  displays: readonly WireDisplay[];
  /** The ids there are. */
  taken: ReadonlySet<string>;
  onClose: () => void;
  /** It is there, also when this is closed by then. `display`: where it is to be shown. Whether all went well: then it is opened. */
  onDone: (id: string, title: string, display?: string) => Promise<boolean>;
}

/** A new screen begins with the size of what it is for. */
export function NewScreen({ starts, widgets, known, displays, taken, onClose, onDone }: Props) {
  const monitors = useMonitors();
  const sizes = [...monitorsOf(monitors), ...usualOf(monitors)];
  const [chosen, setChosen] = useState<string>();
  const [own, setOwn] = useState({ width: 1280, height: 720 });
  const [from, setFrom] = useState("");
  const [display, setDisplay] = useState("");
  const [said, setSaid] = useState("");
  const { isBusy, isAway, isHeld, isOpen, begin, onAway, end } = useOnItsWay();
  const form = useId();
  const name = useRef<HTMLInputElement>(null);
  const isMade = useUnsaved(
    "new screen",
    () => name.current?.value !== "" || chosen !== undefined || from !== "" || display !== "",
  );
  const on = chosen ?? sizes[0]?.id;
  const { width, height } = sizes.find(({ id }) => id === on) ?? own;

  // While a size is typed the pictures come after it.
  const [wide, high] = [useDeferredValue(width), useDeferredValue(height)];
  const start = starts.find(({ name }) => name === from);
  /** It was deleted elsewhere, or its package was, while this is open. */
  const isGone = from !== "" && !start;
  const found = useMemo(
    () => start && arrange(start.doc, { width: wide, height: high }, widgets),
    [start, wide, high, widgets],
  );
  const why = found && "why" in found ? found.why : undefined;

  const submit = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (isGone) return;
    const title = String(new FormData(event.currentTarget).get("title") ?? "").trim() || "New screen";
    begin();
    setSaid("");
    const made = await makeNew({ start, title, size: { width, height }, widgets, taken, onAway });
    if ("why" in made) {
      if (!isOpen.current) return say(`“${title}” isn't made: ${made.why}`);
      end();
      return setSaid(`It isn't made: ${made.why}`);
    }
    // One that went meanwhile isn't in the list any more, which says "No display yet" then.
    const isWell = await onDone(made.id, title, displays.find((one) => one.id === display)?.id);
    if (!isOpen.current) return;
    isMade();
    onClose();
    if (isWell) go("edit", made.id);
  };
  const close = () => isHeld || onClose();
  return (
    <Dialog
      isWide
      title="New screen"
      help="first-screen"
      onClose={close}
      foot={
        <>
          <Button onClick={onClose} disabled={isHeld}>
            {isAway ? "Close" : "Cancel"}
          </Button>
          <Button kind="main" type="submit" form={form} disabled={isBusy || !monitors || isGone || why !== undefined}>
            Make it
          </Button>
        </>
      }
    >
      <form id={form} className={styles.form} onSubmit={submit}>
        <Field label="Name">
          <Text ref={name} name="title" maxLength={LONGEST} placeholder="New screen" />
        </Field>
        <Sizes legend="What it is for" sizes={sizes} value={on} onValue={setChosen} own={own} onOwn={setOwn} />
        <Starts {...{ starts, widgets, known }} width={wide} height={high} value={from} onValue={setFrom} />
        {displays.length > 0 && (
          <Field label="Show it on">
            <Choice
              value={display}
              options={[
                { value: "", title: "No display yet" },
                ...displays.map((one) => ({ value: one.id, title: one.title })),
              ]}
              onChange={(event) => setDisplay(event.target.value)}
            />
          </Field>
        )}
        {(isGone || found || isAway || said) && (
          <div className={styles.notes}>
            {isGone && (
              <Note kind="alert">What you chose isn't there any more. Choose something else to start with.</Note>
            )}
            {found && !("why" in found) && <ArrangeNotes found={found} widgets={widgets} />}
            {why && <Note kind="alert">{why}</Note>}
            {isAway && <Note kind="alert">{awayWith("the screen")}</Note>}
            {said && <Note kind="alert">{said}</Note>}
          </div>
        )}
      </form>
    </Dialog>
  );
}

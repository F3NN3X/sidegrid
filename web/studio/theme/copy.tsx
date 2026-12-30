import { useState } from "react";
import { Button } from "../../ui/button.tsx";
import { Dialog } from "../../ui/dialog.tsx";
import { Field, Text } from "../../ui/field.tsx";
import { Note } from "../../ui/note.tsx";
import { useIsOpen } from "../files/on-its-way.ts";
import { say } from "../frame/messages.tsx";
import { useUnsaved } from "../frame/unsaved.tsx";
import type { Theming } from "./editing.ts";
import { type Made, saveAs } from "./make.ts";

/** As long as the name of a theme can be. */
export const LONGEST = 60;

/** It was made, and not with all that was changed. */
export const withoutThese = (title: string, lacks: string) => `Saved ${title} without these changes. ${lacks}`;

interface Props {
  theming: Theming;
  onMade: (made: Exclude<Made, { why: string }>, title: string) => void;
  onClose: () => void;
}

/** Makes a theme of the user's own of the one that is on, with all that was changed in it. */
export function Copy({ theming: { choice, title: from, changes, around, where }, onMade, onClose }: Props) {
  const [first] = useState(`My ${from}`.slice(0, LONGEST));
  const [title, setTitle] = useState(first);
  const isMade = useUnsaved("copy", () => title !== first);
  const isOpen = useIsOpen();
  const [isBusy, setBusy] = useState(false);
  const [why, setWhy] = useState<string>();
  const name = title.trim();
  const save = async () => {
    if (!name || isBusy) return;
    setBusy(true);
    const made = await saveAs(choice.use, name, changes, around);
    // Closed meanwhile: it is there, and nothing wears it.
    if (!isOpen.current) {
      if ("why" in made) return say(`Couldn't save ${name}. ${made.why}`);
      return say(made.lacks ? withoutThese(name, made.lacks) : `Saved ${name}.`);
    }
    setBusy(false);
    if ("why" in made) return setWhy(made.why);
    isMade();
    onMade(made, name);
  };
  return (
    <Dialog
      title="Save as theme"
      onClose={onClose}
      foot={
        <>
          <Button onClick={onClose}>Cancel</Button>
          <Button kind="main" disabled={!name || isBusy} onClick={save}>
            {isBusy ? "Saving" : "Save"}
          </Button>
        </>
      }
    >
      <p>{`Creates your own theme from ${from} with your changes. ${where === "page" ? "This page" : "This screen"} will use it. ${from} stays unchanged.`}</p>
      <Field label="Theme name">
        <Text
          value={title}
          maxLength={LONGEST}
          onChange={({ target }) => setTitle(target.value)}
          onKeyDown={(event) => event.key === "Enter" && void save()}
        />
      </Field>
      {why && (
        <Note kind="alert">
          <p>{why}</p>
        </Note>
      )}
    </Dialog>
  );
}

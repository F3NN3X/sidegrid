import { useState } from "react";
import { Button } from "../../ui/button.tsx";
import { Dialog } from "../../ui/dialog.tsx";
import { Field, Text } from "../../ui/field.tsx";
import { Note } from "../../ui/note.tsx";
import type { Around } from "../draw/around.ts";
import { makeOwn } from "../files/own.ts";
import { LONGEST } from "../files/whole.ts";
import { useUnsaved } from "../frame/unsaved.tsx";
import { originOf } from "../pick/widget/kinds.ts";
import { sourceOf } from "../pick/widget/thing.ts";

interface CopyProps {
  name: string;
  title: string;
  around: Around;
  onMade: (name: string, title: string) => void;
  onClose: () => void;
}

/** Makes one of the user's own from another. */
export function CopyQuestion({ name: from, title: was, around, onMade, onClose }: CopyProps) {
  const isMine = originOf(from) === "mine";
  const [first] = useState(() => (isMine ? `${was.slice(0, LONGEST - 5)} copy` : `My ${was}`.slice(0, LONGEST)));
  const [title, setTitle] = useState(first);
  const isMade = useUnsaved("copy", () => title !== first);
  const [isBusy, setBusy] = useState(false);
  const [why, setWhy] = useState<string>();
  const name = title.trim();
  const make = async () => {
    if (!name || isBusy) return;
    setBusy(true);
    const made = await makeOwn(from, name, around);
    setBusy(false);
    if ("why" in made) return setWhy(made.why);
    isMade();
    onMade(made.name, name);
  };
  const source = sourceOf(around, from);
  const plugin = source.startsWith("pkg.") && around.packages[source.slice("pkg.".length)];
  return (
    <Dialog
      help="own-widgets/begin"
      title={isMine ? `Copy ${was}` : "Make your own"}
      onClose={onClose}
      foot={
        <>
          <Button onClick={onClose}>Cancel</Button>
          <Button kind="main" disabled={!name || isBusy} onClick={() => void make()}>
            {isBusy ? "Making it" : "Make it"}
          </Button>
        </>
      }
    >
      <p>
        {`You get a copy of ${was} that is ${isMine ? "a widget by itself" : "yours"}. Screens that have ${was} keep it as it is.`}
        {plugin && ` The copy goes on showing the values of ${plugin}, so that has to stay installed.`}
      </p>
      <Field label="Its name">
        <Text
          value={title}
          maxLength={LONGEST}
          onChange={({ target }) => setTitle(target.value)}
          onKeyDown={(event) => event.key === "Enter" && void make()}
        />
      </Field>
      {why && <Note kind="alert">{why}</Note>}
    </Dialog>
  );
}

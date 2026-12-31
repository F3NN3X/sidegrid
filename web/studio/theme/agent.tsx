import { type ComponentProps, useRef, useState } from "react";
import type { WireGuide } from "../../formats/types.ts";
import { Button } from "../../ui/button.tsx";
import { Dialog } from "../../ui/dialog.tsx";
import { Field, Text, useField } from "../../ui/field.tsx";
import { Note } from "../../ui/note.tsx";
import type { Around } from "../draw/around.ts";
import { LONGEST } from "../files/names.ts";
import { useUnsaved } from "../frame/unsaved.tsx";
import styles from "./dialogs.module.css";
import { readyFor, startNew, textFor } from "./make.ts";

const Area = (props: ComponentProps<"textarea">) => (
  <textarea className={styles.text} spellCheck={false} {...useField()} {...props} />
);

interface Props {
  /** The theme it is for. Left out: a new one. */
  own?: { name: string; title: string };
  around: Around;
  /** There is a new one now. */
  onMade: (name: string) => void;
  onClose: () => void;
}

/** Makes a folder with what an agent has to know, and a text to give it. Nothing is started: which agent it is is for the user to say. */
export function Agent({ own, around, onMade, onClose }: Props) {
  const [first] = useState(own?.title ?? "My theme");
  const [title, setTitle] = useState(first);
  const [isBusy, setBusy] = useState(false);
  const [why, setWhy] = useState<string>();
  const [{ folder, aside }, setReady] = useState<Partial<WireGuide>>({});
  const [copied, setCopied] = useState<{ say: string; works: boolean }>();
  /** A second try goes on with the theme the first one made. */
  const made = useRef(own?.name);
  const text = useRef<HTMLTextAreaElement>(null);
  const isMade = useUnsaved("agent", () => title !== first);
  const name = title.trim();
  const make = async () => {
    if (!name || isBusy) return;
    setBusy(true);
    setWhy(undefined);
    if (!made.current) {
      const is = await startNew(name, around);
      if ("why" in is) {
        setBusy(false);
        return setWhy(is.why);
      }
      made.current = is.name;
      isMade();
      onMade(is.name);
    }
    const ready = await readyFor(made.current);
    setBusy(false);
    if ("why" in ready) return setWhy(ready.why);
    setReady(ready);
  };
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(text.current?.value ?? "");
      setCopied({ say: "Prompt copied. Paste it into your coding agent and describe your changes.", works: true });
    } catch {
      // The browser doesn't let the page do it. Then the user can.
      text.current?.select();
      setCopied({ say: "Couldn't copy. Press Ctrl+C to copy the selected text.", works: false });
    }
  };
  return (
    <Dialog
      title={own ? `Continue with ${own.title}` : "Create with an agent"}
      onClose={onClose}
      foot={
        folder ? (
          <>
            <Button onClick={copy}>Copy prompt</Button>
            <Button kind="main" onClick={onClose}>
              Done
            </Button>
          </>
        ) : (
          <>
            <Button onClick={onClose}>Cancel</Button>
            <Button kind="main" disabled={!name || isBusy} onClick={make}>
              {own ? "Prepare folder" : "Create folder"}
            </Button>
          </>
        )
      }
    >
      {folder ? (
        <>
          <p>Open your agent in this folder and give it the text. You see here what it makes each time it saves.</p>
          {aside && (
            <Note>
              <p>{`Existing AGENTS.md saved as ${aside}.`}</p>
            </Note>
          )}
          <Field label="Folder">
            <Text readOnly value={folder} onFocus={({ target }) => target.select()} />
          </Field>
          <Field label="Prompt">
            <Area ref={text} defaultValue={textFor(name, folder)} />
          </Field>
          {copied && (
            <Note kind="status" works={copied.works}>
              <p>{copied.say}</p>
            </Note>
          )}
        </>
      ) : (
        <>
          <p>
            {own
              ? "Its folder gets a guide for an agent, such as Claude Code or Codex, and you get a text to give it. Nothing else in the folder is changed, and no program is started."
              : "You get a folder with a plain theme and a guide for an agent, such as Claude Code or Codex, and a text to give it. No program is started."}
          </p>
          {!own && (
            <Field label="Theme name">
              <Text
                value={title}
                maxLength={LONGEST}
                disabled={made.current !== undefined}
                onChange={({ target }) => setTitle(target.value)}
                onKeyDown={(event) => event.key === "Enter" && void make()}
              />
            </Field>
          )}
        </>
      )}
      {why && (
        <Note kind="alert">
          <p>{why}</p>
        </Note>
      )}
    </Dialog>
  );
}

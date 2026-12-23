import { useId, useRef, useState } from "react";
import type { Display, Displays } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { Dialog } from "../../../ui/dialog.tsx";
import { Field, Text } from "../../../ui/field.tsx";
import { Note } from "../../../ui/note.tsx";
import type { Doc } from "../../files/document.ts";
import { say } from "../../frame/messages.tsx";
import { newAddress, save } from "../../pick/display/window.ts";
import styles from "./window.module.css";

interface Props {
  file: Doc<Displays>;
  /** The display that gets an address. Left out: a new one. */
  own?: Display;
  /** Its page has a key, which is over with a new address. */
  isPaired?: boolean;
  onClose: () => void;
  /** It has one. The dialog stays until the user has copied it. */
  onMade: (id: string) => void;
}

/** An address with a display's key, for a program on this PC that shows web pages. It is shown once: only its hash is kept. */
export function InProgram({ file, own, isPaired, onClose, onMade }: Props) {
  const [address, setAddress] = useState<string>();
  const [said, setSaid] = useState("");
  const [isBusy, setBusy] = useState(false);
  /** The new one is there already, and only its address isn't. */
  const made = useRef(own?.id);
  const field = useRef<HTMLInputElement>(null);
  const form = useId();

  const make = async (title: string) => {
    setBusy(true);
    setSaid("");
    const saved = made.current
      ? { id: made.current }
      : await save(file, undefined, { title: title.trim() || "InfoPanel" });
    if ("id" in saved) {
      made.current = saved.id;
      const done = await newAddress(saved.id);
      if ("address" in done) {
        setAddress(done.address);
        onMade(saved.id);
      } else setSaid(done.why);
    } else setSaid(saved.why);
    setBusy(false);
  };
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(address ?? "");
      say("The address is copied.");
      setSaid("");
    } catch {
      field.current?.select();
      setSaid("Windows doesn't let it be copied. The address is marked: press Ctrl+C.");
    }
  };
  return (
    <Dialog
      title="In InfoPanel or Rust Panel"
      help="displays/in-infopanel-or-rust-panel"
      onClose={onClose}
      foot={
        address ? (
          <Button kind="main" onClick={onClose}>
            Done
          </Button>
        ) : (
          <>
            <Button onClick={onClose}>Cancel</Button>
            <Button kind="main" type="submit" form={form} disabled={isBusy}>
              Make the address
            </Button>
          </>
        )
      }
    >
      {address ? (
        <>
          <Field label="Address">
            <div className={styles.address}>
              <Text ref={field} readOnly value={address} onFocus={(event) => event.target.select()} />
              <Button icon="copy" onClick={copy}>
                Copy
              </Button>
            </div>
          </Field>
          <Note>
            It is shown only now. The key of the display is in it: whoever has it sees what the display shows. If you
            lose it, make another one, and this one is over.
          </Note>
          <ol className={styles.steps}>
            <li>In InfoPanel or Rust Panel, make a profile for the display, and turn on Web Page.</li>
            <li>Paste the address as its URL.</li>
            <li>Turn on Interactive, so touches get to the page.</li>
          </ol>
        </>
      ) : (
        <>
          <p className={styles.lead}>
            Both can show a web page on a display. They get an address of their own, which needs no code.
          </p>
          {isPaired && own && (
            <Note>
              {own.kind === "window"
                ? `The window of “${own.title}” closes with that.`
                : `The address “${own.title}” has now is over with that: whatever shows it stops until it has the new one.`}
            </Note>
          )}
          <form
            id={form}
            className={styles.form}
            onSubmit={(event) => {
              event.preventDefault();
              void make(String(new FormData(event.currentTarget).get("title") ?? ""));
            }}
          >
            {!own && (
              <Field label="Name">
                <Text name="title" maxLength={60} placeholder="InfoPanel" />
              </Field>
            )}
          </form>
        </>
      )}
      {said && <Note kind="alert">{said}</Note>}
    </Dialog>
  );
}

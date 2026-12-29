import { useState } from "react";
import { Button } from "../../../ui/button.tsx";
import { Note } from "../../../ui/note.tsx";
import { say } from "../../frame/messages.tsx";
import styles from "./form.module.css";

/** A text that goes in a field at the service, exactly as it is. */
export function Copied({ text }: { text: string }) {
  const [failed, setFailed] = useState(false);
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(text);
      say("Address copied.");
      setFailed(false);
    } catch {
      setFailed(true);
    }
  };
  return (
    <>
      <div className={styles.copied}>
        <code data-copy>{text}</code>
        <Button onClick={copy} aria-label="Copy the address">
          Copy
        </Button>
      </div>
      {failed && <Note kind="alert">Couldn't copy it. Select the address and copy it yourself.</Note>}
    </>
  );
}

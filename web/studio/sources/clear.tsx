import { useRef, useState } from "react";
import { Ask } from "../../ui/ask.tsx";
import { Button, Buttons } from "../../ui/button.tsx";
import { Dialog } from "../../ui/dialog.tsx";
import { Note } from "../../ui/note.tsx";
import { say } from "../frame/messages.tsx";
import { ask, whyNot } from "../server.ts";

/** Clears the history of one value, or of all when none is named. What is wrong is said where it was asked. */
function useClear(name: string | undefined, onCleared: () => void) {
  const [isBusy, setBusy] = useState(false);
  const [wrong, setWrong] = useState<string>();
  const clear = async () => {
    setBusy(true);
    setWrong(undefined);
    let why: string | undefined;
    try {
      const of = name === undefined ? "" : `?${new URLSearchParams({ name })}`;
      const answer = await ask(`/api/history${of}`, { method: "DELETE" });
      why = answer.ok ? undefined : await whyNot(answer);
    } catch {
      why = "The server doesn't answer.";
    }
    setBusy(false);
    setWrong(why);
    if (!why) onCleared();
  };
  return { isBusy, wrong, clear };
}

/** Of one value, where it is shown. */
export function ClearOne({ id, label, onCleared }: { id: string; label: string; onCleared: () => void }) {
  const [isAsked, setAsked] = useState(false);
  const button = useRef<HTMLButtonElement>(null);
  const { isBusy, wrong, clear } = useClear(id, () => {
    say(`The history of ${label} is cleared.`);
    onCleared();
  });
  if (!isAsked)
    return (
      <Buttons>
        <Button ref={button} icon="trash" onClick={() => setAsked(true)}>
          Clear its history
        </Button>
      </Buttons>
    );
  return (
    <Ask by={button} yes="Clear" busy={isBusy} onYes={clear} onNo={() => setAsked(false)}>
      <p>
        Clear what was kept of {label}? Its graphs begin again from now, and on a display that is on now once its page
        is loaded again. This can't be taken back.
      </p>
      {wrong && <Note kind="alert">{wrong}</Note>}
    </Ask>
  );
}

export function ClearAll({ onDone, onCleared }: { onDone: () => void; onCleared: () => void }) {
  const { isBusy, wrong, clear } = useClear(undefined, () => {
    say("The history of all values is cleared.");
    onCleared();
    onDone();
  });
  return (
    <Dialog
      title="Clear the history of all values?"
      onClose={onDone}
      foot={
        <>
          <Button onClick={onDone}>Keep</Button>
          <Button kind="bad" disabled={isBusy} onClick={clear}>
            Clear
          </Button>
        </>
      }
    >
      <p>
        Every graph on every screen begins again from now, and on a display that is on now once its page is loaded
        again. This can't be taken back.
      </p>
      <p>To clear only one value, choose it in the list.</p>
      {wrong && <Note kind="alert">{wrong}</Note>}
    </Dialog>
  );
}

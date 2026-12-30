import { useCallback, useEffect, useRef, useSyncExternalStore } from "react";
import { flushSync } from "react-dom";
import { Button } from "../../ui/button.tsx";
import { Dialog } from "../../ui/dialog.tsx";
import { askBeforeMoving } from "../moved.ts";
import { inApp } from "./app.ts";
import { giveUp } from "./follow.ts";

/** Who has something that can be lost: whether it has, asked when it matters. Nothing that is typed is kept here. */
const unsaved = new Map<string, () => boolean>();

interface Question {
  go: () => void;
  /** The user said no, or the question went away without an answer. */
  stay?: (isAnswered: boolean) => void;
  /** Why it is asked, when the user did nothing. */
  why?: string;
}
/** There is one at a time. */
let open: Question | undefined;
const listeners = new Set<() => void>();

function put(question?: Question) {
  open = question;
  for (const call of listeners) call();
}

/** Whoever asked the one that was open hears that it goes. */
function ask(question?: Question) {
  const before = open;
  put(question);
  before?.stay?.(false);
}

const listen = (call: () => void) => {
  listeners.add(call);
  return () => listeners.delete(call);
};

/**
 * Says that this part of a section has something to save. `is` tells whether anything is typed now, and is asked only when the user is
 * about to leave. Gives what takes it back: it is saved, and what comes after that asks nothing.
 */
export function useUnsaved(whose: string, is: () => boolean): () => void {
  const isOver = useRef(false);
  const own = useRef(is);
  // By then another one can be open that has the same name.
  const drop = useCallback(() => unsaved.get(whose) === own.current && unsaved.delete(whose), [whose]);
  useEffect(() => {
    if (isOver.current) return;
    own.current = is;
    unsaved.set(whose, is);
    return () => void drop();
  });
  return useCallback(() => {
    isOver.current = true;
    drop();
  }, [drop]);
}

/** Whether a form has something else in it than what it was opened with. Fields without a name aren't part of what is saved. */
export function isTyped(form: HTMLFormElement | null): boolean {
  return [...(form?.elements ?? [])].some((field) => {
    if (field instanceof HTMLSelectElement)
      return field.name !== "" && [...field.options].some((option) => option.selected !== option.defaultSelected);
    if (field instanceof HTMLTextAreaElement) return field.name !== "" && field.value !== field.defaultValue;
    if (!(field instanceof HTMLInputElement) || field.name === "") return false;
    const isTick = field.type === "checkbox" || field.type === "radio";
    return isTick ? field.checked !== field.defaultChecked : field.value !== field.defaultValue;
  });
}

/** Whether anything is typed in this window now that would be lost. */
export const isUnsaved = () => [...unsaved.values()].some((is) => is());

// A reload or a closed tab asks nothing of the above, so the browser asks, in its own words. A window of the app is asked by the app (closing.ts).
window.addEventListener("beforeunload", (event) => {
  if (!inApp && isUnsaved()) event.preventDefault();
});

/**
 * Does what makes something that is typed go away. If there is anything, the user is asked first. `whose`: only that goes. Left out, all
 * of it does. `stay` is done when the user says no. Gives how the question is taken back.
 */
export function leave(
  go: () => void,
  { whose, stay, why }: { whose?: string } & Omit<Question, "go"> = {},
): () => void {
  const going = whose === undefined ? [...unsaved.keys()] : [whose];
  if (!going.some((one) => unsaved.get(one)?.())) {
    go();
    return () => {};
  }
  const question: Question = {
    go: () => {
      // It is asked once, also when the part is still there for a moment.
      for (const one of going) unsaved.delete(one);
      go();
    },
    stay,
    why,
  };
  ask(question);
  return () => {
    if (open === question) ask();
  };
}

/** Why the window goes, and until when what is typed can be saved: the server keeps the port before for ten seconds (http/rounds.rs). */
const MOVES = {
  kept: "Sidegrid changed ports. Stay and save within 10 seconds to keep your edits. This window will reconnect after saving.",
  over: "You can no longer save here because Sidegrid changed ports. Stay to copy your edits before leaving.",
};

askBeforeMoving({
  isThere: isUnsaved,
  // The one about this can be asked in other words.
  canAsk: () => !open || Object.values(MOVES).some((why) => why === open?.why),
  ask: (time, go, lost) => leave(go, { stay: (isAnswered) => isAnswered || lost(), why: MOVES[time] }),
});

export function LeaveQuestion() {
  const question = useSyncExternalStore(listen, () => open);
  // The press that led to it can go on, and would drag what lies behind it.
  useEffect(() => {
    if (question) giveUp();
  }, [question]);
  if (!question) return null;
  const answer = (then?: () => void) => {
    // Gone before anything else goes: whoever had the focus before can then have it again.
    flushSync(() => put());
    then?.();
  };
  const stay = () => answer(() => question.stay?.(true));
  return (
    <Dialog
      title="Leave without saving?"
      onClose={stay}
      foot={
        <>
          <Button onClick={stay}>Stay</Button>
          <Button kind="main" onClick={() => answer(question.go)}>
            Leave without saving
          </Button>
        </>
      }
    >
      <p>{question.why ?? "You have unsaved changes."}</p>
    </Dialog>
  );
}

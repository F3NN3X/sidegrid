import { useEffect, useState } from "react";
import { flushSync } from "react-dom";
import { Button } from "../../ui/button.tsx";
import { Dialog } from "../../ui/dialog.tsx";
import { giveUp } from "./follow.ts";

/** Who has something that can be lost: whether it has, asked when it matters. Nothing that is typed is kept here. */
const unsaved = new Map<string, () => boolean>();

interface Question {
  go: () => void;
  stay?: () => void;
}
let ask: (question: Question | undefined) => void = () => {};

/**
 * Says that this part of a section has something to save. `is` tells whether anything is typed now, and is asked only when the user is
 * about to leave.
 */
export function useUnsaved(whose: string, is: () => boolean) {
  useEffect(() => {
    unsaved.set(whose, is);
    return () => {
      unsaved.delete(whose);
    };
  });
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

/**
 * Does what makes something that is typed go away. If there is anything, the user is asked first. `whose`: only that goes. Left out, all
 * of it does. `stay` is done when the user says no.
 */
export function leave(go: () => void, { whose, stay }: { whose?: string; stay?: () => void } = {}) {
  const going = whose === undefined ? [...unsaved.keys()] : [whose];
  if (!going.some((one) => unsaved.get(one)?.())) return go();
  ask({
    go: () => {
      // It is asked once, also when the part is still there for a moment.
      for (const one of going) unsaved.delete(one);
      go();
    },
    stay,
  });
}

/** The user is back where the question began. */
export const forget = () => ask(undefined);

export function LeaveQuestion() {
  const [question, setQuestion] = useState<Question>();
  useEffect(() => {
    ask = setQuestion;
    return () => {
      ask = () => {};
    };
  }, []);
  // The press that led to it can go on, and would drag what lies behind it.
  useEffect(() => {
    if (question) giveUp();
  }, [question]);
  if (!question) return null;
  const answer = (then?: () => void) => {
    // Gone before anything else goes: whoever had the focus before can then have it again.
    flushSync(() => setQuestion(undefined));
    then?.();
  };
  const stay = () => answer(question.stay);
  return (
    <Dialog
      title="Leave without saving?"
      onClose={stay}
      foot={
        <>
          <Button onClick={stay}>Stay</Button>
          <Button kind="main" onClick={() => answer(question.go)}>
            Leave
          </Button>
        </>
      }
    >
      <p>What you typed isn't saved.</p>
    </Dialog>
  );
}

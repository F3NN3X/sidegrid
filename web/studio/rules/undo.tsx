import { useEffect, useRef } from "react";
import { Button } from "../../ui/button.tsx";
import type { Doc, State } from "../files/document.ts";
import { isKey, keysOf } from "../frame/keys/list.ts";
import { TEXTS, useKeys } from "../frame/keys.ts";
import { say } from "../frame/messages.tsx";
import { useOffers } from "../frame/search/offers.ts";

/** Undo and redo of this file by their keys and in the search, and what the file has to say. */
export function useUndo<T extends object>(file: Doc<T>, { said, canUndo, canRedo }: State<T>) {
  /** What was said before this was opened is no news. */
  const heard = useRef(said);
  useEffect(() => {
    if (said === heard.current) return;
    heard.current = said;
    // Of the old work the top line asks.
    if (said && said.about !== "old") say(said.text);
  }, [said]);
  useKeys((event) => {
    const done = isKey(event, "redo") ? "redo" : isKey(event, "undo") ? "undo" : undefined;
    if (!done) return;
    event.preventDefault();
    file[done]();
  }, TEXTS);
  useOffers([
    ...(canUndo ? [{ title: "Undo", run: () => file.undo() }] : []),
    ...(canRedo ? [{ title: "Redo", run: () => file.redo() }] : []),
  ]);
}

/** The same as buttons, for the top line. */
export function UndoButtons<T extends object>({ file, state }: { file: Doc<T>; state: State<T> }) {
  return (
    <>
      <Button
        kind="bare"
        icon="undo"
        tip={`Undo (${keysOf("undo")})`}
        disabled={!state.canUndo}
        onClick={() => file.undo()}
      />
      <Button
        kind="bare"
        icon="redo"
        tip={`Redo (${keysOf("redo")})`}
        disabled={!state.canRedo}
        onClick={() => file.redo()}
      />
    </>
  );
}

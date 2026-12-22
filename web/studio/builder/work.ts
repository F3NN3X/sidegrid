import { useCallback, useEffect, useMemo, useRef, useState, useSyncExternalStore } from "react";
import type { Widget } from "../../formats/types.ts";
import type { Change, How, State } from "../files/document.ts";
import { idOf } from "../files/own.ts";
import { useFile } from "../files/use.ts";
import { say } from "../frame/messages.tsx";
import { useUnsaved } from "../frame/unsaved.tsx";
import { Draft } from "./draft.ts";
import type { Spec } from "./parts.ts";
import { onSeen, placeNow } from "./still.ts";

/** A widget that is being changed, whoever it belongs to. */
export interface Work {
  /** Such as `mine/my-cpu`. */
  name: string;
  widget: Widget;
  /** The same, as it is by now: somebody else can have changed it since it was drawn. */
  now: () => Widget | undefined;
  isMine: boolean;
  change: (change: Change<Widget>, how?: How) => void;
  undo: () => void;
  redo: () => void;
  canUndo: boolean;
  canRedo: boolean;
}

/** Does that, or says that it can't be done. Whether it was. What waits and finds no place later the document says itself. */
export function changePart(work: Work, at: string, to: (spec: Spec) => Spec | undefined, how?: How) {
  const [seen, now] = [work.widget, work.now()];
  const isThere = now !== undefined && placeNow(seen, at, now) !== undefined;
  if (isThere) work.change(onSeen(seen, at, to), how);
  else say("What you changed was taken away or changed somewhere else, so your change to it is gone.");
  return isThere;
}

/** One of the user's own: it is saved as it is changed. `state` says how its file stands, also when there is no widget to change. */
export function useOwn(name: string): {
  work?: Work;
  state: Omit<State<Widget>, "doc">;
  old: { take(): void; drop(): void };
} {
  const { file, doc: widget, ...state } = useFile("widgets", idOf(name));
  const { canUndo, canRedo, said } = state;
  const heard = useRef(said);
  useEffect(() => {
    if (said === heard.current) return;
    heard.current = said;
    // Of old work the top line asks.
    if (said && said.about !== "old") say(said.text);
  }, [said]);
  const change = useCallback<Work["change"]>((to, how) => void file.change(to, how), [file]);
  const work = useMemo(
    () =>
      widget && {
        ...{ name, widget, change, canUndo, canRedo },
        now: () => file.state().doc,
        isMine: true,
        undo: () => file.undo(),
        redo: () => file.redo(),
      },
    [name, widget, change, canUndo, canRedo, file],
  );
  return { work, state, old: { take: () => file.takeOld(), drop: () => file.dropOld() } };
}

/** One of somebody else: what is changed is only here, and whoever leaves is asked first. `isKept`: it was made the user's own. */
export function useOther(name: string, from: Widget): { work: Work; draft: Draft; isKept: { current: boolean } } {
  // It stays what it was made from, also when a new version of the package comes meanwhile.
  const [draft] = useState(() => new Draft(from));
  const isKept = useRef(false);
  const widget = useSyncExternalStore(draft.listen, draft.now);
  useUnsaved("widget", () => draft.canUndo() && !isKept.current);
  const change = useCallback<Work["change"]>((to, how) => draft.change(to, how), [draft]);
  const [canUndo, canRedo] = [draft.canUndo(), draft.canRedo()];
  const work = useMemo(
    () => ({
      ...{ name, widget, change, canUndo, canRedo },
      now: draft.now,
      isMine: false,
      undo: () => draft.undo(),
      redo: () => draft.redo(),
    }),
    [name, widget, change, canUndo, canRedo, draft],
  );
  return { work, draft, isKept };
}

import { useCallback, useEffect, useMemo, useRef, useState, useSyncExternalStore } from "react";
import type { Widget } from "../../formats/types.ts";
import type { Change, How, Made, State } from "../files/document.ts";
import { idOf } from "../files/own.ts";
import { useFile } from "../files/use.ts";
import { say } from "../frame/messages.tsx";
import { useUnsaved } from "../frame/unsaved.tsx";
import type { Spec } from "../pick/part/parts.ts";
import { onSeen, placeNow } from "../pick/part/still.ts";
import { Draft } from "./draft.ts";

/** What is said and asked before a change, and what comes after it. */
export interface More {
  /** What it does beside what was asked for. With this, or when a card would lose something, the user is asked first. */
  says?: readonly string[];
  title?: string;
  yes?: string;
  then?: () => void;
}

/** A widget that is being changed, whoever it belongs to. */
export interface Work {
  /** Such as `mine/my-cpu`. */
  name: string;
  widget: Widget;
  /** The same, as it is by now: somebody else can have changed it since it was drawn. */
  now: () => Widget | undefined;
  isMine: boolean;
  /** What was made of it. Undefined: the user is asked first, or it is a widget that is only changed here. */
  change: (change: Change<Widget>, how?: How, more?: More) => Made | undefined;
  /** What undo or redo would make of it now. Undefined: there is nothing to do so with, or no card has it yet. */
  wouldBe: (way: "undo" | "redo") => Widget | undefined;
  undo: () => void;
  redo: () => void;
  canUndo: boolean;
  canRedo: boolean;
}

export const IS_GONE = "What you changed was taken away or changed somewhere else, so your change to it is gone.";

/** Does that, or says that it can't be done. Whether it was. What waits and finds no place later the document says itself. */
export function changePart(work: Work, at: string, to: (spec: Spec) => Spec | undefined, how?: How) {
  const [seen, now] = [work.widget, work.now()];
  const isThere = now !== undefined && placeNow(seen, at, now) !== undefined;
  if (isThere) work.change(onSeen(seen, at, to), how);
  else say(IS_GONE);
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
  const change = useCallback<Work["change"]>(
    (to, how, more) => {
      const made = file.change(to, how);
      more?.then?.();
      return made;
    },
    [file],
  );
  const work = useMemo(
    () =>
      widget && {
        ...{ name, widget, change, canUndo, canRedo },
        now: () => file.state().doc,
        isMine: true,
        wouldBe: (way: "undo" | "redo") => file.wouldBe(way),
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
  const change = useCallback<Work["change"]>(
    (to, how, more) => {
      draft.change(to, how);
      more?.then?.();
      return undefined;
    },
    [draft],
  );
  const [canUndo, canRedo] = [draft.canUndo(), draft.canRedo()];
  const work = useMemo(
    () => ({
      ...{ name, widget, change, canUndo, canRedo },
      now: draft.now,
      isMine: false,
      wouldBe: () => undefined,
      undo: () => draft.undo(),
      redo: () => draft.redo(),
    }),
    [name, widget, change, canUndo, canRedo, draft],
  );
  return { work, draft, isKept };
}

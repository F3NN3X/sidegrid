import { useCallback, useEffect, useMemo, useRef, useState, useSyncExternalStore } from "react";
import type { Piece, Widget } from "../../formats/types.ts";
import type { Change, Doc, How, Made, State } from "../files/document.ts";
import { idOf } from "../files/own.ts";
import { useFile } from "../files/use.ts";
import { say } from "../frame/messages.tsx";
import { useUnsaved } from "../frame/unsaved.tsx";
import type { Spec } from "../pick/part/parts.ts";
import { type AsWidget, asPiece, asWidget } from "../pick/part/shared.ts";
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
  /** It has changes that are nowhere but here, also when they can't be undone any more. Never one of the user's own. */
  isOnlyHere: boolean;
}

export const IS_GONE = "The item was removed or changed somewhere else, so your change to it was lost.";

/** Does that, or says that it can't be done. Whether it was. What waits and finds no place later the document says itself. */
export function changePart(work: Work, at: string, to: (spec: Spec) => Spec | undefined, how?: How) {
  const [seen, now] = [work.widget, work.now()];
  const isThere = now !== undefined && placeNow(seen, at, now) !== undefined;
  if (isThere) work.change(onSeen(seen, at, to), how);
  else say(IS_GONE);
  return isThere;
}

interface Kept {
  work?: Work;
  state: Omit<State<object>, "doc">;
  old: { take(): void; drop(): void };
}

/** One of the user's own: it is saved as it is changed. `state` says how its file stands, also when there is no widget to change. */
export const useOwn = (name: string): Kept => useKept(name, useFile("widgets", idOf(name)), itself, itself);
const itself = <T>(one: T): T => one;

const SHARED = "piece/";
export const isSharedPart = (name: string) => name.startsWith(SHARED);
export const idOfShared = (name: string) => name.slice(SHARED.length);
/** A shared part of the user's own, as a widget with nothing but it. */
export const useShared = (id: string): Kept => useKept(SHARED + id, useFile("pieces", id), asWidget, onPiece);
const onPiece =
  (to: Change<Widget>): Change<Piece> =>
  (piece) => {
    const next = to(asWidget(piece));
    return next && asPiece(next as AsWidget, piece);
  };

function useKept<T extends object>(
  name: string,
  { file, doc, ...state }: State<T> & { file: Doc<T> },
  read: (doc: T) => Widget,
  onDoc: (to: Change<Widget>) => Change<T>,
): Kept {
  const widget = doc && read(doc);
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
      const made = file.change(onDoc(to), how);
      more?.then?.();
      return made;
    },
    [file, onDoc],
  );
  const readIf = useCallback((doc: T | undefined) => doc && read(doc), [read]);
  const work = useMemo(
    () =>
      widget && {
        ...{ name, widget, change, canUndo, canRedo },
        now: () => readIf(file.state().doc),
        isMine: true,
        isOnlyHere: false,
        wouldBe: (way: "undo" | "redo") => readIf(file.wouldBe(way)),
        undo: () => file.undo(),
        redo: () => file.redo(),
      },
    [name, widget, change, canUndo, canRedo, file, readIf],
  );
  return { work, state, old: { take: () => file.takeOld(), drop: () => file.dropOld() } };
}

/** One of somebody else: what is changed is only here, and whoever leaves is asked first. `isKept`: it was made the user's own. */
export function useOther(name: string, from: Widget): { work: Work; draft: Draft; isKept: { current: boolean } } {
  // It stays what it was made from, also when a new version of the package comes meanwhile.
  const [draft] = useState(() => new Draft(from));
  const isKept = useRef(false);
  const widget = useSyncExternalStore(draft.listen, draft.now);
  useUnsaved("widget", () => draft.isChanged() && !isKept.current);
  const change = useCallback<Work["change"]>(
    (to, how, more) => {
      draft.change(to, how);
      more?.then?.();
      return undefined;
    },
    [draft],
  );
  const [canUndo, canRedo, isOnlyHere] = [draft.canUndo(), draft.canRedo(), draft.isChanged()];
  const work = useMemo(
    () => ({
      ...{ name, widget, change, canUndo, canRedo, isOnlyHere },
      now: draft.now,
      isMine: false,
      wouldBe: () => undefined,
      undo: () => draft.undo(),
      redo: () => draft.redo(),
    }),
    [name, widget, change, canUndo, canRedo, isOnlyHere, draft],
  );
  return { work, draft, isKept };
}

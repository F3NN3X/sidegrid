import { type ReactNode, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Looker } from "../../engine/scripts/look.ts";
import type { Widget, WireChecked, WireError } from "../../formats/types.ts";
import { Button, Buttons } from "../../ui/button.tsx";
import { Note } from "../../ui/note.tsx";
import { Segments } from "../../ui/segments.tsx";
import { Old } from "../draw/where.tsx";
import type { Doc } from "../files/document.ts";
import { idOf } from "../files/own.ts";
import { same } from "../files/parts.ts";
import { settled } from "../files/settled.ts";
import { troubleOf } from "../files/trouble.ts";
import { files, useFile } from "../files/use.ts";
import { useFormAround } from "../form/around.tsx";
import { inWords } from "../form/words.ts";
import { isKey, keysOf } from "../frame/keys/list.ts";
import { useKeys } from "../frame/keys.ts";
import { ask, onServer } from "../server.ts";
import { type Lines, type Mistake, TextField } from "./field.tsx";
import styles from "./file.module.css";
import { lineOf, linesOf, placeOfPart, typedOver, written } from "./text.ts";
import * as typing from "./typed.ts";
import type { Work } from "./work.ts";

/** After so long without another key it is looked for mistakes, in ms. */
const REST = 500;
/** Bytes of a script that a display reads (LARGEST_SCRIPT in crates/sidegrid-formats). */
const LARGEST_SCRIPT = 256 * 1024;
const NO_MISTAKES: readonly Mistake[] = [];
const IS_AWAY = "Sidegrid isn't responding, so the file can't be checked. Your edits stay here.";

/** Under these names what is typed is kept: of a widget's file, and of its script. */
export const keysOfFile = (name: string) => [name, `${name} view.js`] as const;
/** Whether something is typed in one of them that isn't in it. */
export const isTypedIn = (name: string) => keysOfFile(name).some(typing.isTyped);

/** What was typed over `base`, on `now`. Undefined: somebody changed the same place, or with `isMineFirst` that place is gone. */
type Over = (base: string, text: string, now: string, isMineFirst?: boolean) => string | undefined;

/**
 * The file was given this. Once the server has said something to that it isn't typed any more, or it is again: also when nobody looks at the
 * text by then.
 */
async function given<T extends object>(id: string, text: string, file: Doc<T>, read: (doc: T) => string, over: Over) {
  const { doc } = file.state();
  typing.sent(id, text, doc ? read(doc) : text);
  const mine = typing.typedIn(id)?.sent;
  const after = (await settled(file, { waits: () => true })).doc;
  // More was given meanwhile, and that is waited for too.
  if (!mine || typing.typedIn(id)?.sent !== mine) return;
  const now = after && read(after);
  typing.settle(id, now !== undefined && over(mine.base, mine.text, now) === now);
}

/** One file as text, and how what is typed comes into it. */
interface Given {
  /** What is typed is kept under this name. */
  id: string;
  label: string;
  now: string;
  isReadOnly: boolean;
  /** What is typed goes in for all of it, and not only where it was changed. */
  isWhole?: boolean;
  /** What is wrong in it. It throws when that can't be told. */
  check: (text: string) => Promise<readonly Mistake[]>;
  over: Over;
  /** Gives it to the file. The user can be asked before. */
  give: (base: string, text: string, isMineFirst: boolean) => void;
  /** The line that is to be seen. */
  line?: (text: string) => number | undefined;
  /** Before what can be done with it, and what is said over and under it. */
  head: ReactNode;
  notes?: ReactNode;
  foot?: ReactNode;
  onLeave: () => void;
}

function File({ id, label, now, isReadOnly, isWhole, check, over, give, line, head, notes, foot, onLeave }: Given) {
  const typed = typing.useTyped(id);
  const lines = useRef<Lines>(null);
  const [wrong, setWrong] = useState(NO_MISTAKES);
  const [why, setWhy] = useState<string>();
  /** The same place was changed by somebody else, or what is typed finds no place at all. */
  const [clash, setClash] = useState<"same" | "none">();
  const [isBusy, setBusy] = useState(false);
  const isTyped = typing.isTyped(id);
  const last = useRef({ now, check });
  last.current = { now, check };

  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const isOpen = useRef(true);
  const look = useCallback(() => {
    clearTimeout(timer.current);
    timer.current = setTimeout(async () => {
      const text = typing.typedIn(id)?.text ?? last.current.now;
      const found = await last.current.check(text).catch(() => undefined);
      if (found && isOpen.current) setWhy(undefined);
      // What was typed meanwhile is looked at next.
      if (found && isOpen.current && text === (typing.typedIn(id)?.text ?? last.current.now)) setWrong(found);
    }, REST);
  }, [id]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: also when the file is another one.
  useEffect(() => {
    if (!isReadOnly) look();
  }, [look, now, isReadOnly]);
  // Nobody could say what is wrong as long as the server was away.
  useEffect(() => (isReadOnly ? undefined : onServer(look)), [look, isReadOnly]);
  useEffect(() => {
    isOpen.current = true;
    return () => {
      isOpen.current = false;
      clearTimeout(timer.current);
    };
  }, []);

  // One that is chosen elsewhere is brought into view, and nobody who types is taken away from there.
  const goal = useMemo(() => line?.(typing.typedIn(id)?.text ?? now), [line, id, now]);
  useEffect(() => {
    if (goal !== undefined && document.activeElement?.tagName !== "TEXTAREA") lines.current?.go(goal, false);
  }, [goal]);

  const save = async (isMineFirst = false) => {
    if (isBusy || !typing.isTyped(id)) return;
    setBusy(true);
    setWhy(undefined);
    try {
      for (;;) {
        const typed = typing.typedIn(id);
        // Undone meanwhile: nothing is left to save.
        if (!typed || !typing.isTyped(id)) return;
        const { text, base } = typed;
        const found = await check(text);
        if (!isOpen.current) return;
        // Typed on meanwhile.
        if (typing.typedIn(id)?.text !== text) continue;
        setWrong(found);
        if (found.length > 0) return lines.current?.go(found[0]?.line ?? 1);
        if (over(base, text, last.current.now, isMineFirst) === undefined)
          return setClash(isMineFirst ? "none" : "same");
        setClash(undefined);
        return give(base, text, isMineFirst);
      }
    } catch {
      if (isOpen.current) setWhy(IS_AWAY);
    } finally {
      setBusy(false);
    }
  };
  useKeys((event) => {
    if (!isKey(event, "save") || isReadOnly) return;
    event.preventDefault();
    void save();
  }, "dialog");
  const isOther = isTyped && typed !== undefined && !typed.sent && typed.base !== now;
  if (clash && !isOther) setClash(undefined);
  const dropIt = (
    <Button
      onClick={() => {
        typing.drop(id);
        setWhy(undefined);
        look();
      }}
    >
      Discard edits
    </Button>
  );
  return (
    <section className={styles.file} aria-label="Widget file">
      <div className={styles.head}>
        {head}
        <small role="status">{isReadOnly ? "Read-only" : isTyped ? "Unsaved edits" : ""}</small>
        {!isReadOnly && (
          <Button
            kind="main"
            disabled={!isTyped || isBusy}
            tip={`Undo these edits together (${keysOf("save")})`}
            onClick={() => void save()}
          >
            Save text
          </Button>
        )}
      </div>
      <div className={styles.notes}>
        {notes}
        {why && <Note kind="alert">{why}</Note>}
        {isOther &&
          (clash === "none" ? (
            <Note kind="alert">
              <p>
                Your changes can't be applied: something you changed was moved, removed or added elsewhere. Nothing was
                saved, and your text is still here.
              </p>
              <Buttons>{dropIt}</Buttons>
            </Note>
          ) : clash || isWhole ? (
            <Note kind="alert">
              <p>
                {isWhole
                  ? "The file changed elsewhere. Saving will replace the entire file, including those changes."
                  : "This section changed elsewhere. Saving will overwrite those changes."}
              </p>
              <Buttons>
                <Button onClick={() => void save(true)}>Overwrite</Button>
                {dropIt}
              </Buttons>
            </Note>
          ) : (
            <Note>
              <p>
                The file changed here or in another window. Your text is still here, and saving combines it with those
                changes.
              </p>
              <Buttons>{dropIt}</Buttons>
            </Note>
          ))}
      </div>
      <TextField
        ref={lines}
        {...{ label, isReadOnly, wrong, onLeave }}
        text={typed?.text ?? now}
        onType={(text) => {
          typing.type(id, text, last.current.now);
          look();
        }}
      />
      {wrong.length > 0 && (
        <ul className={styles.wrong} aria-label="Mistakes">
          {wrong.map(({ line, problem, fix }) => (
            <li key={`${line} ${problem}`}>
              <button type="button" onClick={() => lines.current?.go(line)}>
                <b>{`Line ${line}`}</b>
                <span>
                  {`${problem}.`} {fix && <small>{`${fix.charAt(0).toUpperCase()}${fix.slice(1)}.`}</small>}
                </span>
              </button>
            </li>
          ))}
        </ul>
      )}
      {foot}
    </section>
  );
}

/** What the checker finds wrong in this text, each on its line. It throws when the server can't say. */
async function mistakesOf(id: string, text: string): Promise<readonly Mistake[]> {
  const headers = { "content-type": "application/json" };
  const answer = await ask(`/api/check/widgets/${encodeURIComponent(id)}`, { method: "POST", headers, body: text });
  if (answer.status === 422) {
    const { say } = ((await answer.json()) as WireError).error;
    const [, problem = say, line] = /^(.*?) at line (\d+) column \d+$/s.exec(say) ?? [];
    return [{ line: Number(line ?? 1), problem }];
  }
  if (!answer.ok) throw new Error(String(answer.status));
  const { findings } = (await answer.json()) as WireChecked;
  const found = findings.filter(({ level }) => level === "error");
  if (found.length === 0) {
    // The checker reads a little more than the browser does.
    try {
      JSON.parse(text);
    } catch (error) {
      return [{ line: 1, problem: String((error as Error).message) }];
    }
    return NO_MISTAKES;
  }
  const lines = linesOf(text);
  const all = found.map(({ at, problem, fix }) => ({ line: lineOf(lines, at), problem, fix: fix || undefined }));
  return all.sort((a, b) => a.line - b.line);
}

const read = (text: string) => JSON.parse(text) as Widget;

interface Props {
  work: Work;
  /** The part that is chosen: its line is brought into view. */
  chosen: string | undefined;
  /** Whose it is, in words. */
  whose: string;
  onLeave: () => void;
  /** What undo and redo are about as long as a script is open. */
  onSteps: (steps: Steps | undefined) => void;
}
export type Steps = Pick<Work, "canUndo" | "canRedo" | "undo" | "redo">;

/** The widget's file as text beside its sizes, and its script when it has one. */
export function FilePane({ work, chosen, whose, onLeave, onSteps }: Props) {
  const { name, widget, isMine } = work;
  const [forFile, forScript] = keysOfFile(name);
  const [which, show] = useState<"widget" | "script">(() =>
    widget.script && !(typing.isTyped(forFile) && !typing.isTyped(forScript)) ? "script" : "widget",
  );
  const now = useMemo(() => written(widget), [widget]);
  const check = useCallback((text: string) => mistakesOf(idOf(name), text), [name]);
  const over = useCallback<Over>((base, text, now, isMineFirst) => {
    const [had, next] = [read(now), typedOver(read(base), read(text), isMineFirst)(read(now))];
    return next && (same(next, had) ? now : written(next));
  }, []);
  const line = useMemo(() => {
    if (chosen === undefined) return undefined;
    return (text: string) => {
      try {
        JSON.parse(text);
      } catch {
        return undefined;
      }
      return lineOf(linesOf(text), placeOfPart(chosen));
    };
  }, [chosen]);
  const head =
    widget.script && isMine ? (
      <Segments
        label="File"
        options={[
          { value: "widget", title: "widget.json" },
          { value: "script", title: "view.js" },
        ]}
        value={which}
        onValue={show}
      />
    ) : (
      <b>widget.json</b>
    );
  const notes = !isMine && (
    <Note>
      <p>{`This widget is ${whose.charAt(0).toLowerCase()}${whose.slice(1)}, so its file can only be read. Save it as your own to change it.`}</p>
    </Note>
  );
  if (widget.script && isMine && which === "script")
    return <ScriptFile key={forScript} {...{ work, head, onLeave, onSteps }} id={forScript} />;
  return (
    <File
      key={forFile}
      id={forFile}
      label="Widget file"
      {...{ now, check, over, line, head, notes, onLeave }}
      isReadOnly={!isMine}
      give={(base, text, isMineFirst) => {
        const then = () => void given(forFile, text, files.open("widgets", idOf(name)), written, over);
        work.change(typedOver(read(base), read(text), isMineFirst), { isWhole: true }, { then });
      }}
    />
  );
}

interface ScriptProps extends Pick<Props, "work" | "onLeave" | "onSteps"> {
  id: string;
  head: ReactNode;
}

function ScriptFile({ work: { name, widget }, id, head, onLeave, onSteps }: ScriptProps) {
  const { file, doc, ...state } = useFile("scripts", idOf(name));
  const { canUndo, canRedo } = state;
  useEffect(() => {
    onSteps({ canUndo, canRedo, undo: () => file.undo(), redo: () => file.redo() });
    return () => onSteps(undefined);
  }, [onSteps, file, canUndo, canRedo]);
  const looker = useMemo(() => new Looker(), []);
  useEffect(() => () => looker.close(), [looker]);
  const check = useCallback(
    async (text: string) => {
      if (new TextEncoder().encode(text).length > LARGEST_SCRIPT)
        return [
          { line: 1, problem: `Script exceeds ${LARGEST_SCRIPT / 1024} KB. Reduce its size for displays to load it.` },
        ];
      const mistake = await looker.mistake(text);
      return mistake ? [{ line: mistake.line, problem: mistake.why }] : NO_MISTAKES;
    },
    [looker],
  );
  const over = useCallback<Over>(
    (base, text, now, isMineFirst) => (isMineFirst || now === base || now === text ? text : undefined),
    [],
  );
  const trouble = troubleOf(state);
  if (!doc)
    return (
      <section className={styles.file} aria-label="Widget file">
        <div className={styles.head}>{head}</div>
        {(state.is === "missing" || trouble) && (
          <div className={styles.notes}>
            <Note kind="alert">{state.is === "missing" ? "Missing view.js. Check the widget folder." : trouble}</Note>
          </div>
        )}
      </section>
    );
  return (
    <File
      {...{ id, check, over, head, onLeave }}
      label="Widget script"
      now={doc.text}
      isReadOnly={false}
      isWhole
      give={(base, text, isMineFirst) => {
        file.change(({ text: now }) => (over(base, text, now, isMineFirst) === undefined ? undefined : { text }), {
          isWhole: true,
        });
        void given(id, text, file, (doc) => doc.text, over);
      }}
      notes={
        <>
          {trouble && <Note kind="alert">{trouble}</Note>}
          {state.hasOld && <Old what="script" onTake={() => file.takeOld()} onDrop={() => file.dropOld()} />}
        </>
      }
      foot={<MayRead widget={widget} />}
    />
  );
}

/** What a script may read. It is said in the widget's file. */
function MayRead({ widget: { reads, settings = [] } }: { widget: Widget }) {
  const { names } = useFormAround();
  return (
    <section className={styles.may} aria-label="Read permissions">
      <b>Allowed data</b>
      <ul>
        {reads?.map((one) => (
          <li key={one}>
            {names.about(one)?.label ?? inWords(one.slice(one.lastIndexOf(".") + 1))} <small>{one}</small>
          </li>
        ))}
        {settings.length > 0 && <li>Its own settings</li>}
      </ul>
      <small>Nothing else: no other value, no file and no internet. The list is “reads” in widget.json.</small>
    </section>
  );
}

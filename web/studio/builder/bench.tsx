import { type PointerEvent, type ReactNode, useCallback, useMemo, useRef, useState } from "react";
import { flushSync } from "react-dom";
import type { Card, Widget } from "../../formats/types.ts";
import { Button, Buttons } from "../../ui/button.tsx";
import { Choice } from "../../ui/choice.tsx";
import { Group } from "../../ui/details.tsx";
import { type State as Color, Dot } from "../../ui/dot.tsx";
import { Icon } from "../../ui/icon.tsx";
import { Note } from "../../ui/note.tsx";
import { Segments } from "../../ui/segments.tsx";
import type { Around } from "../draw/around.ts";
import { type AsDisplay, useDrawn } from "../draw/drawn.ts";
import top from "../draw/line.module.css";
import { oneCard } from "../draw/one.ts";
import { lastOpen, ownOf } from "../draw/own.ts";
import { placesOfWidget } from "../draw/used.ts";
import { whoseIs } from "../draw/whose.ts";
import { MINE } from "../files/whole.ts";
import { FormProvider } from "../form/around.tsx";
import type { Chosen } from "../form/settings.ts";
import { go } from "../frame/address.ts";
import { FileMenu } from "../frame/export/file-menu.tsx";
import { isKey, keysOf, type ShortcutId } from "../frame/keys/list.ts";
import { TEXTS, useKeys } from "../frame/keys.ts";
import { Layout } from "../frame/layout.tsx";
import { say } from "../frame/messages.tsx";
import { useOffers } from "../frame/search/offers.ts";
import { InTop } from "../frame/top.tsx";
import { useUnsaved } from "../frame/unsaved.tsx";
import { AddDialog } from "../pick/part/add.tsx";
import type { Field } from "../pick/part/fields.ts";
import {
  add,
  copy,
  type Goal,
  goalOf,
  isNot,
  listAt,
  move,
  type Not,
  type Placed,
  remove,
  type Step,
} from "../pick/part/move.ts";
import { FROM_SCRIPT, lineOf, listOf, nameOf, type Part, partAt, pressed, register } from "../pick/part/parts.ts";
import { sourceFor, writtenAs } from "../pick/part/put.ts";
import { tie } from "../pick/part/settings.ts";
import { onSeen, placeNow } from "../pick/part/still.ts";
import { type Seen, Tree } from "../pick/part/tree.tsx";
import { useCalled, useFields } from "../pick/part/words.ts";
import { CalledHere } from "../pick/value/now.ts";
import { Arrangements } from "./arrangements.tsx";
import canvas from "./canvas.module.css";
import { type Arranged, Canvas, Trail } from "./canvas.tsx";
import { Carried, carry } from "./carry.tsx";
import file from "./file.module.css";
import { FilePane, isTypedIn, keysOfFile, type Steps } from "./file.tsx";
import { useGate } from "./gate.tsx";
import { Nothing } from "./idle.tsx";
import { arrangementOf, arrangementsOf, calledOf, placeOf, VIEW } from "./layouts.ts";
import styles from "./list.module.css";
import { OwnSettings, Presets } from "./own-settings.tsx";
import panel from "./panel.module.css";
import { PartPanel, useWrong, WholePanel } from "./panel.tsx";
import { seatOf } from "./seat.ts";
import { useTyped } from "./typed.ts";
import { Values } from "./values.tsx";
import { IS_GONE, type Work } from "./work.ts";

/** The part that is chosen. */
interface Kept {
  /** Where it stands in the widget as it was then. */
  at: string;
  widget: Widget;
  /** The part that was under the press, for the next one at the same place. */
  under?: string;
  /** It stays the same one wherever it goes. */
  id: number;
}

/** The same part in the widget as it is now. It goes when it isn't there any more, or can't be told from another. */
function followed({ at, widget, under, id }: Kept, now: Widget): Kept | undefined {
  const place = placeNow(widget, at, now);
  return place === undefined ? undefined : { at: place, widget: now, id, ...(place === at && { under }) };
}

const PLAIN: AsDisplay = { effects: "none" };
const NOTHING: readonly Seen[] = [];
const DETAILS = 'aside[aria-label="Details"]';
const FILE = 'section[aria-label="Its file"] textarea';
const VALUES = 'nav input[type="search"]';
const STEPS: readonly (Step & ShortcutId)[] = ["earlier", "later", "out", "into"];
const lineIn = (at: string) => document.querySelector<HTMLElement>(`nav [data-line="${CSS.escape(at)}"]`);

/** Where the choice is after one went: at the next one there, the one before it, or what it was in. */
function after(widget: Widget, at: string): string | undefined {
  const { box, way, number } = listAt(at) ?? {};
  const all = box === undefined ? [] : [at, `${box}/${way}/${Number(number) - 1}`, box];
  return all.find((one) => partAt(widget, one));
}

export interface BenchProps {
  work: Work;
  around: Around;
  /** The screen and the card that the user came from. */
  from: { screen?: string; card?: string };
  /** How it stands, in the top line. */
  saved: { color: Color; words: string };
  trouble?: string;
  /** What else is in the top line. */
  tools?: ReactNode;
  /** Its file is beside the sizes, and not what can be said of a part. */
  isFile: boolean;
  onFile: (isFile: boolean) => void;
  onSave: () => void;
}

/** The widget in three sizes, its parts on the left, and what can be said of the chosen one on the right. */
export function Bench(props: BenchProps) {
  const { work: given, around, from, saved, trouble, tools, isFile, onFile, onSave } = props;
  const { work, question } = useGate(given, around);
  const { name, widget, isMine } = work;
  // Before anything of it is drawn.
  useMemo(() => register(widget), [widget]);
  const places = useMemo(() => placesOfWidget(around, name), [around, name]);
  const screens = useMemo(() => ownOf(around).filter(({ id }) => around.screens.get(MINE + id)?.doc), [around]);
  const [wearer, setWearer] = useState(() => from.screen ?? places[0]?.id ?? lastOpen(screens)?.[0]);
  const on = screens.some(({ id }) => id === wearer) ? wearer : screens[0]?.id;
  const found = seatOf(work, around, on, on === from.screen ? from.card : undefined);
  // The same one as long as nothing of it is another: so nothing is drawn again for a card beside it.
  const last = useRef(found);
  if (JSON.stringify(last.current) !== JSON.stringify(found)) last.current = found;
  const seat = last.current;

  /** What is tried for its settings, beside what the card has. */
  const [tried, setTried] = useState<{ of: Card; chosen: Chosen | undefined }>();
  const chosenSettings =
    tried && tried.of.id === seat.card.id ? tried.chosen : (seat.card.settings as Chosen | undefined);
  /** The arrangement that every size shows, because the user asked for it. Otherwise each has its own. */
  const [asked, showArrangement] = useState<string>();
  const shown = asked !== undefined && arrangementsOf(widget).includes(asked) ? asked : undefined;
  const card = useMemo((): Card => {
    const { settings: _, ...rest } = seat.card;
    const settings = chosenSettings && { settings: chosenSettings as Card["settings"] };
    return { ...rest, ...settings, ...(shown && { layout: shown }) };
  }, [seat, chosenSettings, shown]);
  const onChosen = useCallback(
    (to: (now: Chosen | undefined) => Chosen | undefined) =>
      setTried((now) => {
        const had = now && now.of.id === seat.card.id ? now.chosen : (seat.card.settings as Chosen | undefined);
        return { of: seat.card, chosen: to(had) };
      }),
    [seat],
  );

  const wrong = useWrong(work, around.widgets.get(name)?.doc);
  const [kept, setChoice] = useState<Kept>();
  const choice = kept && kept.widget !== widget ? followed(kept, widget) : kept;
  if (choice !== kept) setChoice(choice);
  const count = useRef(0);
  const [tab, setTab] = useState<"parts" | "values">("parts");
  const [target, setTarget] = useState<string>();
  const [seen, setSeen] = useState<readonly Seen[]>(NOTHING);
  const [arranged, setArranged] = useState<Arranged>({ by: {}, shown: [] });
  const onDrawn = useCallback((all: readonly Seen[], arranged: Arranged) => {
    setSeen(all);
    setArranged(arranged);
  }, []);
  const [isAdding, setAdding] = useState(false);
  const [isTold, setTold] = useState(false);
  const [isIdle, setIdle] = useState(false);
  /** Those of the script, as long as that is open. */
  const [ofScript, setSteps] = useState<Steps>();
  const steps = ofScript ?? work;
  const [forFile, forScript] = keysOfFile(name);
  useTyped(forFile);
  useTyped(forScript);
  const isTyped = isTypedIn(name);
  useUnsaved("file", () => isTypedIn(name));
  const part = widget.script ? undefined : partAt(widget, choice?.at);
  const line = part ? lineOf(widget, part.at) : [];
  const onPress = useCallback(
    (next: string | undefined) => {
      if (next?.startsWith(FROM_SCRIPT)) return;
      const id = ++count.current;
      setChoice((now) => {
        if (next === undefined) return undefined;
        const at = pressed(widget, next, now?.under, now?.at);
        return { at, widget, under: next, id: now?.at === at ? now.id : id };
      });
    },
    [widget],
  );
  const choose = useCallback(
    (at: string) => {
      const id = ++count.current;
      setChoice((now) => ({ at, widget, id: now?.at === at ? now.id : id }));
    },
    [widget],
  );
  /** Does something with the parts as they were seen, on what is there by now, and the choice goes along. */
  const arrange = (does: (now: Widget, find: (at: string) => string | undefined) => Placed | Not | undefined) => {
    const seen = work.widget;
    let done: Placed | Not | undefined;
    const isInList = document.activeElement?.closest('[role="tree"]') != null;
    const then = () => {
      if (!done || isNot(done)) return;
      const { at, widget } = done;
      const id = at !== undefined && placeNow(seen, choice?.at ?? "", widget) === at ? choice?.id : ++count.current;
      flushSync(() => setChoice(at === undefined ? undefined : { at, widget, id: id ?? 0 }));
      if (isInList && at !== undefined) lineIn(at)?.focus();
    };
    const change = (now: Widget) => {
      done = does(now, (at) => placeNow(seen, at, now));
      return done && !isNot(done) ? done.widget : undefined;
    };
    work.change(change, { isWhole: true }, { then });
    if (!done) say(IS_GONE);
    else if (isNot(done)) say(`${done.why}.`);
  };
  const put = (at: string, goal: Goal) =>
    arrange((now, find) => {
      const [own, to] = [find(at), find(goal.at)];
      return own === undefined || to === undefined ? undefined : move(now, own, { ...goal, at: to });
    });
  const step = (at: string, by: Step) => {
    const goal = goalOf(widget, at, by);
    if (isNot(goal)) say(`${goal.why}.`);
    else put(at, goal);
  };
  const takeAway = (at: string) =>
    arrange((now, find) => {
      const own = find(at);
      const gone = own === undefined ? undefined : remove(now, own);
      return !gone || isNot(gone) ? gone : { ...gone, at: after(gone.widget, own as string) };
    });
  const copyIt = (at: string) =>
    arrange((now, find) => {
      const own = find(at);
      return own === undefined ? undefined : copy(now, own);
    });
  /** Each card can choose this field of the chosen part from now on. */
  const onTie = (field: Field) => {
    if (!part) return;
    const { at, spec } = part;
    const called = field.control.is === "condition" ? `Show ${nameOf(spec).toLowerCase()}` : field.title;
    const title = tie(widget, spec, field, called)?.settings.at(-1)?.title ?? called;
    work.change(
      (now) => {
        const place = placeNow(widget, at, now);
        const own = partAt(now, place)?.spec;
        const tied = own && tie(now, own, field, called);
        const next = tied && onSeen(now, place as string, () => tied.spec)(now);
        return next && { ...next, settings: tied.settings as Widget["settings"] };
      },
      { isWhole: true },
    );
    say(`Each card can choose “${title}” now.`);
  };
  // A drag goes on while the widget changes: it asks here, each time, for how it is by then.
  const now = useRef({ widget, choose, put });
  now.current = { widget, choose, put };
  /** Something came down on a part: let go there it is a press, and otherwise the part goes along. */
  const hold = (next: string, event: PointerEvent, onStill?: () => void) => {
    const isInChosen = part && listAt(part.at) && next.startsWith(`${part.at}/`);
    carry(event, isInChosen ? part.at : next, {
      now: () => now.current.widget,
      onStill,
      onBegin: (at) => now.current.choose(at),
      onDrop: (at, goal) => now.current.put(at, goal),
    });
  };
  const onHold = (next: string | undefined, event: PointerEvent) => {
    if (next === undefined || next.startsWith(FROM_SCRIPT)) onPress(next);
    else hold(next, event, () => onPress(next));
  };
  const toValues = () => {
    flushSync(() => setTab("values"));
    document.querySelector<HTMLElement>(VALUES)?.focus();
  };
  const toParts = () => {
    flushSync(() => setTab("parts"));
    document.querySelector<HTMLElement>('nav [role="treeitem"][tabindex="0"]')?.focus();
  };
  const leave = () => (from.screen ? go("edit", from.screen) : go("widgets"));
  // One that isn't the user's is made theirs from its file too, also when nothing of it was changed.
  const save = () => (isMine || !(work.canUndo || isFile) ? undefined : onSave());
  const toFile = () => {
    flushSync(() => onFile(true));
    document.querySelector<HTMLElement>(FILE)?.focus();
  };

  useOffers([
    ...(steps.canUndo ? [{ title: "Undo", run: steps.undo }] : []),
    ...(steps.canRedo ? [{ title: "Redo", run: steps.redo }] : []),
    { title: isFile ? "Back to its parts" : "Show its file as text", run: isFile ? () => onFile(false) : toFile },
  ]);
  // Also while something is typed.
  useKeys((event) => {
    // One's own file hears it itself.
    if (!isKey(event, "save") || (isFile && isMine)) return;
    event.preventDefault();
    save();
  }, "dialog");
  // Also from the text itself.
  useKeys((event) => {
    if (!isKey(event, "file")) return;
    event.preventDefault();
    if (isFile) onFile(false);
    else toFile();
  }, "dialog");
  useKeys((event) => {
    const isAtDetails = (event.target as Element).closest?.("aside") !== null;
    if (part && !isAtDetails) {
      const by = STEPS.find((id) => isKey(event, id));
      const isCopy = isKey(event, "copyPart");
      if (by || isCopy || isKey(event, "deletePart")) {
        event.preventDefault();
        if (by) return step(part.at, by);
        return isCopy ? copyIt(part.at) : takeAway(part.at);
      }
    }
    const does = isKey(event, "redo") ? steps.redo : isKey(event, "undo") ? steps.undo : undefined;
    if (does) {
      does();
      event.preventDefault();
    } else if (isKey(event, "back")) {
      if (tab === "values") toParts();
      else if (part) setChoice(undefined);
      else if (isFile) onFile(false);
    } else if (isKey(event, "addPart") && !widget.script) {
      event.preventDefault();
      setAdding(true);
    } else if (isKey(event, "findValue") && !widget.script) {
      event.preventDefault();
      toValues();
    }
  }, TEXTS);

  const { width, height, worn } = seat;
  const screen = useMemo(() => oneCard(worn, card, width, height), [worn, card, width, height]);
  const drawn = useDrawn(screen, PLAIN);
  const whose = whoseIs(name, around);
  const pages = places.map(({ title, pages, isEverywhere }) =>
    isEverywhere ? `${title}, on every page` : `${title} (${pages.map((page) => page.title).join(", ")})`,
  );
  const settings = { chosen: chosenSettings, onChosen };
  const source = sourceFor(name, widget);
  const own = part && arrangementOf(part.at);
  const isAway = own !== undefined && arranged.shown.length > 0 && !arranged.shown.includes(own);
  const root = placeOf(shown ?? arranged.now ?? VIEW);
  const inTop = (
    <InTop>
      <Button kind="bare" className={top.screens} onClick={leave}>
        {from.screen ? "Edit" : "Widgets"}
      </Button>
      <span className={top.next}>
        <Icon name="right" />
      </span>
      <h1 className={top.title}>
        <span className={top.where}>
          <b>{widget.title}</b>
          <small>{whose}</small>
        </span>
      </h1>
      <FileMenu
        exports={isMine ? [{ title: "Export this widget…", what: { kind: "widget", name } }] : []}
        items={
          isMine
            ? [
                "line",
                // Where it is, and the way back, are said under Widgets.
                {
                  id: "delete",
                  title: "Delete this widget…",
                  icon: "trash",
                  bad: true,
                  onChoose: () => go("widgets", "delete", name),
                },
              ]
            : undefined
        }
      />
      <span className={top.space} />
      {tools}
      <p className={panel.saved} role="status" aria-label="How it is saved">
        <Dot state={saved.color} />
        <span>{saved.words}</span>
      </p>
      {!isMine && (
        <Button
          kind="main"
          disabled={!work.canUndo && !isFile}
          tip={`A widget of your own with what you changed (${keysOf("save")})`}
          onClick={save}
        >
          Save as your own
        </Button>
      )}
      <Button
        data-file
        aria-pressed={isFile}
        tip={`Its file as text, beside the sizes (${keysOf("file")})`}
        onClick={() => (isFile ? onFile(false) : toFile())}
      >
        As text
      </Button>
      <Button kind="bare" icon="undo" tip={`Undo (${keysOf("undo")})`} disabled={!steps.canUndo} onClick={steps.undo} />
      <Button kind="bare" icon="redo" tip={`Redo (${keysOf("redo")})`} disabled={!steps.canRedo} onClick={steps.redo} />
    </InTop>
  );
  if (!drawn) return inTop;
  return (
    <FormProvider card={card} widget={widget} drawn={drawn}>
      {inTop}
      <Layout
        isCanvas
        list={
          // biome-ignore lint/a11y/noStaticElementInteractions: Escape in the search is heard here.
          <div
            className={styles.side}
            onKeyDown={(event) => {
              if (event.key !== "Escape" || tab !== "values") return;
              event.preventDefault();
              event.stopPropagation();
              toParts();
            }}
          >
            {!widget.script && (
              <div className={styles.head}>
                <Segments
                  label="What is listed"
                  options={[
                    { value: "parts", title: "Parts" },
                    { value: "values", title: "Values" },
                  ]}
                  value={tab}
                  onValue={setTab}
                />
                <Button
                  icon="plus"
                  tip={`Add a part beside the chosen one, or into it (${keysOf("addPart")})`}
                  onClick={() => setAdding(true)}
                >
                  Add
                </Button>
              </div>
            )}
            <Listed work={work} part={part}>
              {tab === "values" && !widget.script ? (
                <Values
                  {...{ work, source }}
                  chosen={part}
                  connection={card.connection}
                  onTarget={setTarget}
                  onChoose={choose}
                />
              ) : (
                <Tree
                  {...{ widget, seen }}
                  chosen={part?.at}
                  onChoose={choose}
                  onHold={(at, event) => hold(at, event)}
                  onEnter={() => document.querySelector<HTMLElement>(isFile ? FILE : DETAILS)?.focus()}
                />
              )}
            </Listed>
          </div>
        }
        details={
          isFile ? undefined : (
            <Listed work={work} part={part}>
              {(fields) =>
                part ? (
                  <PartPanel
                    {...{ work, part, fields, ...settings }}
                    written={(id) => writtenAs(id, source, card.connection)}
                    onClose={() => setChoice(undefined)}
                    {...{ wrong, trouble, onTie }}
                  >
                    <Group>
                      {isAway && (
                        <Note>
                          <p>{`It is in the arrangement “${calledOf(own)}”, which isn't shown now.`}</p>
                          <Button onClick={() => showArrangement(own)}>Show it</Button>
                        </Note>
                      )}
                      <Buttons>
                        <Button
                          icon="copy"
                          tip={`A copy beside it (${keysOf("copyPart")})`}
                          onClick={() => copyIt(part.at)}
                        >
                          Copy
                        </Button>
                        <Button
                          icon="trash"
                          tip={`With all that is in it (${keysOf("deletePart")})`}
                          onClick={() => takeAway(part.at)}
                        >
                          Delete
                        </Button>
                        <Button
                          kind="bare"
                          icon="up"
                          tip={`Earlier (${keysOf("earlier")})`}
                          onClick={() => step(part.at, "earlier")}
                        />
                        <Button
                          kind="bare"
                          icon="down"
                          tip={`Later (${keysOf("later")})`}
                          onClick={() => step(part.at, "later")}
                        />
                      </Buttons>
                    </Group>
                  </PartPanel>
                ) : (
                  <WholePanel {...{ work, whose, wrong, trouble, ...settings }}>
                    {!widget.script && (
                      <Arrangements
                        {...{ work, arranged, shown }}
                        isOnPage={seat.on !== undefined}
                        onShow={showArrangement}
                      />
                    )}
                    <Nothing work={work} onShow={setIdle} />
                    <OwnSettings work={work} onChoose={choose} />
                    <Presets work={work} {...settings} />
                  </WholePanel>
                )
              }
            </Listed>
          )
        }
        detailsOf={part ? `part ${choice?.id}` : "widget"}
      >
        <div className={file.both}>
          <div className={file.sizes}>
            <Canvas
              {...{ name, widget, seat, card, target, onHold }}
              isIdle={isIdle && !isFile && !part}
              on={MINE + (on ?? "none")}
              chosen={part?.at}
              onSeen={onDrawn}
              before={
                <>
                  {isMine && !isTold && pages.length > 0 && (
                    <div className={panel.note} role="note">
                      <Icon name="info" />
                      <p>{`It is on ${pages.join(" and ")}. What you change is seen there at once.`}</p>
                      <Button onClick={() => setTold(true)}>All right</Button>
                    </div>
                  )}
                  {isTyped && !isFile && (
                    <div className={panel.note} role="note">
                      <Icon name="alert" />
                      <p>What you typed in its file isn't saved.</p>
                      <Button onClick={toFile}>Go to it</Button>
                    </div>
                  )}
                </>
              }
            >
              {!widget.script && <Trail line={line} onChoose={choose} />}
              {shown && (
                <div className={canvas.wears}>
                  <small>{`Every size shows “${calledOf(shown)}”`}</small>
                  <Button onClick={() => showArrangement(undefined)}>As on a card</Button>
                </div>
              )}
              {screens.length > 0 && (
                <div className={canvas.wears}>
                  <small>In the theme of</small>
                  <Choice
                    aria-label="In the theme of"
                    value={on}
                    options={screens.map(({ id, title }) => ({ value: id, title }))}
                    onChange={({ target }) => setWearer(target.value)}
                  />
                </div>
              )}
            </Canvas>
          </div>
          {isFile && (
            <FilePane
              {...{ work, whose }}
              chosen={part?.at}
              onLeave={() => document.querySelector<HTMLElement>("button[data-file]")?.focus()}
              onSteps={setSteps}
            />
          )}
        </div>
      </Layout>
      {isAdding && (
        <AddDialog
          {...{ widget, around, root }}
          worn={seat.worn}
          on={MINE + (on ?? "none")}
          // Beside one that nobody sees it would seem that nothing happens.
          chosen={isAway ? undefined : part}
          onAdd={(goal, made) => {
            setAdding(false);
            setTab("parts");
            arrange((now, find) => {
              const at = find(goal.at);
              return at === undefined ? undefined : add(now, { ...goal, at }, made);
            });
          }}
          onClose={() => setAdding(false)}
        />
      )}
      <Carried />
      {question}
    </FormProvider>
  );
}

/** What stands in it knows what the names are called where the chosen part stands. */
function Listed({
  work: { widget },
  part,
  children,
}: {
  work: Work;
  part: Part | undefined;
  children: ReactNode | ((fields: ReturnType<typeof useFields>) => ReactNode);
}) {
  const fields = useFields(part && listOf(widget, part.at));
  const called = useCalled(widget, fields);
  return <CalledHere value={called}>{typeof children === "function" ? children(fields) : children}</CalledHere>;
}

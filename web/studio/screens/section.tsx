import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { Displays, Screen, WireDisplay, WireRemotes } from "../../formats/types.ts";
import { Button } from "../../ui/button.tsx";
import { Choice } from "../../ui/choice.tsx";
import { Dialog } from "../../ui/dialog.tsx";
import { Field, Text } from "../../ui/field.tsx";
import type { MenuItem } from "../../ui/menu.tsx";
import { Empty, Note } from "../../ui/note.tsx";
import { Row, Rows } from "../../ui/rows.tsx";
import { Segments } from "../../ui/segments.tsx";
import { type Around, useAround } from "../draw/around.ts";
import { troubleOf } from "../files/trouble.ts";
import { files, useFile } from "../files/use.ts";
import { go, replace } from "../frame/address.ts";
import { DeletedNotes } from "../frame/deleted-notes.tsx";
import { look, useDisplays } from "../frame/displays.ts";
import { useEvery } from "../frame/every.ts";
import { Layout } from "../frame/layout.tsx";
import { say } from "../frame/messages.tsx";
import type { SectionProps } from "../frame/sections.ts";
import { Top } from "../frame/top.tsx";
import { Waiting } from "../frame/waiting.tsx";
import { ask } from "../server.ts";
import styles from "./cards.module.css";
import { Ghost, type Target, useCarry } from "./carry.tsx";
import { give, shownOf } from "./changes.ts";
import { deleteScreen, forget, namedBy, takeBack, useDeleted } from "./deleted.ts";
import { DisplayCard } from "./display-card.tsx";
import { DisplayDetails } from "./display-details.tsx";
import { LeftNote } from "./left-note.tsx";
import { LetIn, PAGE } from "./let-in.tsx";
import { NewScreen } from "./new-screen.tsx";
import { inOrder, moved, type Order, useOrder, type View } from "./order.ts";
import { type Own, ScreenCard } from "./screen-card.tsx";
import { ScreenDetails } from "./screen-details.tsx";
import { copy, idFor, LONGEST, MINE, sendAway, showOwn } from "./server.ts";

const EVERY = 3000;
const FIRST = "fit";
const ORDERS: { value: Order; title: string }[] = [
  { value: "own", title: "My order" },
  { value: "name", title: "By name" },
];
const VIEWS = [
  { value: "grid", title: "Grid" },
  { value: "list", title: "List" },
] as const satisfies { value: View; title: string }[];

/** What is to be known before a screen is deleted. */
interface Asked {
  own: Own;
  /** The titles of what names it. */
  screens: string[];
  alerts: string[];
  /** Its last edits have mistakes, so they aren't saved. */
  isRefused: boolean;
}

const ownOf = ({ screens }: Around): Own[] =>
  [...screens.values()]
    .filter(({ name }) => name.startsWith(MINE))
    .map(({ name, doc }) => {
      const id = name.slice(MINE.length);
      return { id, title: doc?.title ?? id, doc };
    });

/** Of packages and of Sidegrid: they can be shown, and a new one can be made from them. */
const othersOf = ({ screens }: Around): { name: string; doc: Screen }[] =>
  [...screens.values()].flatMap(({ name, doc }) => (doc && !name.startsWith(MINE) ? [{ name, doc }] : []));

function useRemotes() {
  const [remotes, setRemotes] = useState<WireRemotes["remotes"]>([]);
  const read = useCallback(async () => {
    try {
      const answer = await ask("/api/remotes");
      if (answer.ok) setRemotes(((await answer.json()) as WireRemotes).remotes);
    } catch {
      // It is asked for again soon.
    }
  }, []);
  useEvery(EVERY, read);
  return [remotes, read] as const;
}

/** The displays there are. While the server is gone they are those there were. */
function useLastDisplays(): readonly WireDisplay[] | undefined {
  const now = useDisplays();
  const last = useRef<readonly WireDisplay[]>(undefined);
  if (now !== "gone" && now !== undefined) last.current = now;
  return last.current;
}

/** What shows what: the displays with what is on them now, and all screens. The address names the one the details are about. */
export default function Screens({ rest: [kind, id] }: SectionProps) {
  const around = useAround();
  const displays = useLastDisplays();
  const [remotes, readRemotes] = useRemotes();
  const { file, ...state } = useFile("displays");
  const settings = useFile("settings");
  const layout = useOrder();
  const [typed, setTyped] = useState("");
  const [said, setSaid] = useState("");
  /** The form that lets one in is open: for a new one, or for the one with this id. */
  const [letting, setLetting] = useState<true | string>();
  const [isMaking, setMaking] = useState(false);
  const [asked, setAsked] = useState<Asked>();
  const deleted = useDeleted();
  // Asked for from somewhere else.
  useEffect(() => {
    if (kind !== "new") return;
    setMaking(true);
    replace("screens");
  }, [kind]);

  // By the time it is saved, the displays have it.
  const { is, doc } = state;
  useEffect(() => {
    if (doc && is === "saved") void look();
  }, [is, doc]);

  const own = useMemo(() => (around ? ownOf(around) : []), [around]);
  const others = useMemo(() => (around ? othersOf(around) : []), [around]);
  const all = useMemo(() => inOrder(own, layout.order, layout.own), [own, layout.order, layout.own]);
  const starts = useMemo(() => {
    const mine = own.flatMap((one) => (one.doc?.template ? [{ name: `${MINE}${one.id}`, doc: one.doc }] : []));
    return [...mine, ...others];
  }, [own, others]);
  const widgets = useMemo(
    () => Object.fromEntries([...(around?.widgets ?? [])].flatMap(([name, { doc }]) => (doc ? [[name, doc]] : []))),
    [around?.widgets],
  );
  const taken = useMemo(() => new Set(own.map((one) => one.id)), [own]);

  const close = () => go("screens");
  const nameOf = (screen: string) => around?.screens.get(screen)?.doc?.title ?? screen.split("/").pop();
  const usual = settings.doc?.screen ?? FIRST;

  /** Has a display show this one from now on, also when somebody had it show another one for a while. Whether it does. */
  const giveTo = async (display: string, screen: string | undefined): Promise<"shown" | "not" | "gone"> => {
    // Those of now: it can have been removed elsewhere since this was drawn, or while it is saved.
    const its = () => file.state().doc?.displays.find((one) => one.id === display);
    const before = its();
    if (!before) return "gone";
    if (before.screen !== screen) {
      file.change(give(display, screen));
      // Whatever is in the way is said above the displays.
      if (!(await file.flush())) return "not";
    } else if (displays?.find((one) => one.id === display)?.screen !== screen) {
      const why = await showOwn(display);
      setSaid(why ?? "");
      if (why) return its() ? "not" : "gone";
      void look();
    }
    return its() ? "shown" : "gone";
  };
  const titleOf = (display: string) => displays?.find((one) => one.id === display)?.title ?? "The display";
  const show = async (display: string, screen: string | undefined) => {
    const how = await giveTo(display, screen);
    if (how === "gone") say(`${titleOf(display)} isn't there any more.`);
    else if (how === "shown" && screen) say(`${titleOf(display)} shows ${nameOf(screen)}.`);
  };
  /** Says how it went, also when nobody looks at the screens any more. */
  const onMade = async (id: string, title: string, display?: string): Promise<boolean> => {
    const how = display && (await giveTo(display, `${MINE}${id}`));
    if (!display || !how) say(`${title} is made.`);
    else if (how === "shown") say(`${title} is made, and ${titleOf(display)} shows it.`);
    else if (how === "gone") say(`${title} is made. ${titleOf(display)} isn't there any more.`);
    else say(`${title} is made. ${titleOf(display)} can't show it now: choose it under Screens.`);
    return how !== "not";
  };
  const reorder = (one: string, to: string | undefined) =>
    to &&
    layout.setOwn(
      moved(
        all.map((screen) => screen.id),
        one,
        to,
      ),
    );
  const search = typed.trim().toLowerCase();
  const canOrder = layout.order === "own" && search === "";
  const carry = useCarry(
    (one, to) => (to.kind === "display" ? true : canOrder && to.id !== one),
    (one, to) => (to.kind === "display" ? void show(to.id, `${MINE}${one}`) : reorder(one, to.id)),
  );
  const isOver = (what: Target["kind"], which: string) => carry.over?.kind === what && carry.over.id === which;

  if (!around || !displays || !doc || !settings.doc) {
    const why = is === "broken" ? state.why : settings.is === "broken" ? settings.why : undefined;
    return (
      <>
        <Top title="Screens" />
        <Layout>{why ? <Note kind="alert">{why}</Note> : <Waiting />}</Layout>
      </>
    );
  }

  const hasOthers = settings.doc.network?.others === true;
  const shownOn = (screen: string) =>
    displays.filter((one) => one.screen === `${MINE}${screen}`).map(({ title }) => title);
  const act = async (doing: Promise<string | undefined>, done: string): Promise<boolean> => {
    const why = await doing;
    setSaid(why ?? "");
    if (!why) say(done);
    void look();
    void readRemotes();
    return !why;
  };

  const duplicate = async ({ id: from, title }: Own) => {
    const waits = await files.save("screens", from);
    if (waits) {
      const why = waits.is === "refused" ? "its last changes have mistakes." : "its last changes can't be saved now.";
      return setSaid(`${title} isn't duplicated: ${why}`);
    }
    const next = `${title.slice(0, LONGEST - 5)} copy`;
    const to = idFor(next, taken);
    const made = copy(to, `${MINE}${from}`, next).then((not) => not?.say);
    if (await act(made, `${next} is made.`)) go("screens", "screen", to);
  };
  const naming = { displays: file, settings: settings.file };
  const deleteIt = (one: Own) => {
    setAsked(undefined);
    if (kind === "screen" && id === one.id) close();
    const onWait = () => setSaid(`The server doesn't answer. Whether ${one.title} is deleted shows when it is back.`);
    void act(deleteScreen(one, naming, onWait), `${one.title} is deleted.`);
  };
  const askToDelete = async (one: Own) => {
    const waits = await files.save("screens", one.id);
    const isRefused = waits?.is === "refused";
    if (waits && !isRefused) return setSaid(`${one.title} isn't deleted: its last changes can't be saved now.`);
    const by = await namedBy(one.id, around);
    if (!by) return setSaid(`${one.title} isn't deleted. The server doesn't answer.`);
    const isShown = shownOn(one.id).length > 0 || shownOf(doc, `${MINE}${one.id}`).length > 0;
    const isNamed = by.screens.length > 0 || by.alerts.length > 0;
    if (isShown || isNamed || isRefused || usual === `${MINE}${one.id}`) setAsked({ own: one, ...by, isRefused });
    else deleteIt(one);
  };

  const onDisplays = (one: string): MenuItem[] =>
    displays.map((display) => ({
      id: display.id,
      title: display.title,
      on: display.screen === `${MINE}${one}`,
      onChoose: () => void show(display.id, `${MINE}${one}`),
    }));
  const itemsOf = (one: Own): MenuItem[] => {
    const at = all.indexOf(one);
    const move = (title: string, to: Own | undefined): MenuItem => ({
      id: title,
      title,
      off: !to,
      onChoose: () => reorder(one.id, to?.id),
    });
    return [
      { id: "edit", title: "Edit", icon: "edit", onChoose: () => go("edit", one.id) },
      { id: "copy", title: "Duplicate", icon: "copy", onChoose: () => void duplicate(one) },
      ...(displays.length > 0 ? (["line"] as const) : []),
      ...onDisplays(one.id).map((item) => (item === "line" ? item : { ...item, title: `Show on ${item.title}` })),
      ...(canOrder ? (["line"] as const) : []),
      ...(canOrder ? [move("Move before", all[at - 1]), move("Move behind", all[at + 1])] : []),
      "line",
      { id: "delete", title: "Delete", icon: "trash", bad: true, onChoose: () => void askToDelete(one) },
    ];
  };

  const detailsOf = () => {
    if (kind === "screen" && id && taken.has(id)) {
      const one = own.find((screen) => screen.id === id) as Own;
      return (
        <ScreenDetails
          id={id}
          shownOn={shownOn(id)}
          displays={onDisplays(id)}
          onCopy={() => void duplicate(one)}
          onDelete={() => void askToDelete(one)}
          onClose={close}
        />
      );
    }
    const display = kind === "display" && displays.find((one) => one.id === id);
    const its = display && doc.displays.find((one) => one.id === id);
    if (!display || !its) return undefined;
    const screen = its.screen ?? display.screen;
    const mine = screen?.startsWith(MINE) && taken.has(screen.slice(MINE.length));
    return (
      <DisplayDetails
        display={display}
        own={its}
        file={file}
        screens={choices}
        pages={(screen && around.screens.get(screen)?.doc?.pages) || display.pages}
        onShow={(next) => void show(display.id, next)}
        onEdit={mine && screen ? () => go("edit", screen.slice(MINE.length), display.page) : undefined}
        onSendAway={() => void act(sendAway(`/api/displays/${display.id}/key`), `${display.title} is sent away.`)}
        onLetIn={() => setLetting(display.id)}
        onClose={close}
      />
    );
  };
  const choices = [
    ...all.map((one) => ({ value: `${MINE}${one.id}`, title: one.title })),
    ...others.map(({ name, doc: { title } }) => ({ value: name, title })),
  ];
  const live = displays.filter((display) => display.connections > 0).length;
  const found = all.filter(({ title }) => title.toLowerCase().includes(search));
  const troubles = [said, troubleOf(state), troubleOf(settings)].filter(
    (one, i, list) => one && list.indexOf(one) === i,
  );
  const details = detailsOf();
  return (
    <>
      <Top
        title="Screens"
        about={
          displays.length > 0
            ? `${live} of ${displays.length} ${displays.length === 1 ? "display" : "displays"} on`
            : undefined
        }
      >
        <Button icon="monitor" onClick={() => setLetting(true)}>
          Add a display
        </Button>
        <Button kind="main" icon="plus" onClick={() => setMaking(true)}>
          New screen
        </Button>
      </Top>
      <Layout details={details} detailsOf={details && `${kind} ${id}`}>
        <div className={styles.all}>
          {(troubles.length > 0 || deleted.length > 0) && (
            <div className={styles.notes}>
              {troubles.map((why) => (
                <Note key={why} kind="alert">
                  {why}
                </Note>
              ))}
              <DeletedNotes
                all={deleted}
                onBack={(one) => void act(takeBack(one, naming), `${one.title} is back.`)}
                onClose={forget}
              />
            </div>
          )}
          <section>
            <div className={styles.head}>
              <h2>Displays</h2>
            </div>
            {displays.length === 0 ? (
              <Empty icon="monitor" title="No display yet">
                <p>
                  Open <code>{PAGE}</code> in a browser on this PC
                  {hasOthers && ", or with this PC's name on another device"}. It shows a code, and with that code you
                  let it in here.
                </p>
              </Empty>
            ) : (
              <>
                <LeftNote displays={displays} others={hasOthers} />
                <div className={styles.grid}>
                  {displays.map((display) => (
                    <DisplayCard
                      key={display.id}
                      display={display}
                      screen={display.screen ? around.screens.get(display.screen)?.doc : undefined}
                      on={kind === "display" && id === display.id}
                      isOver={isOver("display", display.id)}
                      onChoose={() => go("screens", "display", display.id)}
                    />
                  ))}
                </div>
                <div className={styles.usual}>
                  <Field label="A display without a screen of its own shows" across>
                    <Choice
                      value={usual}
                      options={[{ value: FIRST, title: "The first screen there is" }, ...choices]}
                      onChange={({ target: { value } }) =>
                        settings.file.change((now) => ({ ...now, screen: value === FIRST ? undefined : value }))
                      }
                    />
                  </Field>
                </div>
              </>
            )}
          </section>
          <section>
            <div className={styles.head}>
              <h2>Your screens</h2>
              {own.length > 1 && (
                <>
                  <Text
                    type="search"
                    aria-label="Search screens"
                    placeholder="Search"
                    value={typed}
                    onChange={(event) => setTyped(event.target.value)}
                  />
                  <Choice
                    className={styles.order}
                    aria-label="Order"
                    value={layout.order}
                    options={ORDERS}
                    onChange={(event) => layout.setOrder(event.target.value as Order)}
                  />
                  <Segments label="Laid out as" options={VIEWS} value={layout.view} onValue={layout.setView} />
                </>
              )}
            </div>
            {own.length === 0 ? (
              <Empty icon="screens" title="You have no screen yet">
                <p>A screen has the pages that a display shows. Make one in the size of what it is for.</p>
              </Empty>
            ) : found.length === 0 ? (
              <p className={styles.about}>No screen is called “{typed.trim()}”.</p>
            ) : (
              <div className={layout.view === "grid" ? styles.grid : styles.list}>
                {found.map((one) => (
                  <ScreenCard
                    key={one.id}
                    own={one}
                    shownOn={shownOn(one.id)}
                    on={kind === "screen" && id === one.id}
                    isOver={isOver("screen", one.id)}
                    items={itemsOf(one)}
                    onChoose={() => carry.wasCarried() || go("screens", "screen", one.id)}
                    onOpen={() => go("edit", one.id)}
                    onTake={(event) => carry.begin(event, one.id, one.title)}
                  />
                ))}
              </div>
            )}
          </section>
          {remotes.length > 0 && (
            <section>
              <div className={styles.head}>
                <h2>Remotes</h2>
              </div>
              <Rows label="Remotes">
                {remotes.map((remote) => (
                  <Row
                    key={remote.id}
                    title={remote.title}
                    about="Changes what the displays show"
                    actions={
                      <Button
                        aria-label={`Send away ${remote.title}`}
                        onClick={() => void act(sendAway(`/api/remotes/${remote.id}`), `${remote.title} is sent away.`)}
                      >
                        Send away
                      </Button>
                    }
                  />
                ))}
              </Rows>
            </section>
          )}
        </div>
      </Layout>
      {carry.carried && <Ghost carried={carry.carried} words={wordsFor(carry.carried.title, carry.over, displays)} />}
      {letting && (
        <LetIn
          displays={[...displays]}
          others={hasOthers}
          which={letting === true ? undefined : letting}
          onClose={() => setLetting(undefined)}
          onDone={(what) => {
            setLetting(undefined);
            say(what);
            void look();
            void readRemotes();
          }}
        />
      )}
      {isMaking && (
        <NewScreen
          starts={starts}
          widgets={widgets}
          known={around.known}
          displays={displays}
          taken={taken}
          onClose={() => setMaking(false)}
          onDone={onMade}
        />
      )}
      {asked && (
        <Dialog
          title={`Delete ${asked.own.title}?`}
          onClose={() => setAsked(undefined)}
          foot={
            <>
              <Button onClick={() => setAsked(undefined)}>Keep it</Button>
              <Button kind="bad" onClick={() => deleteIt(asked.own)}>
                Delete
              </Button>
            </>
          }
        >
          {wordsOf(asked, shownOn(asked.own.id), doc, usual).map((words) => (
            <p key={words}>{words}</p>
          ))}
        </Dialog>
      )}
    </>
  );
}

/** What happens when it is let go here. */
function wordsFor(title: string, over: Target | undefined, displays: readonly WireDisplay[]): string {
  const display = over?.kind === "display" && displays.find(({ id }) => id === over.id);
  return display ? `Show ${title} on ${display.title}` : title;
}

/** What else changes when it is deleted. */
function wordsOf({ own, screens, alerts, isRefused }: Asked, shownOn: string[], displays: Displays, usual: string) {
  const name = `${MINE}${own.id}`;
  const say = (one: string, more: string, count: number) => (count === 1 ? one : more);
  return [
    shownOn.length > 0
      ? `${shownOn.join(", ")} ${say("shows", "show", shownOn.length)} it now, and will show another screen then.`
      : usual === name
        ? "Displays without a screen of their own show it, and will show another one then."
        : shownOf(displays, name).length > 0 && "A display is set to show it, and will show another screen then.",
    screens.length > 0 &&
      `${screens.join(", ")} ${say("opens", "open", screens.length)} it with a touch, which will do nothing then.`,
    alerts.length > 0 &&
      `${say("This alert names", "These alerts name", alerts.length)} it, and won't open it or show on it then: ${alerts.join(", ")}.`,
    isRefused && "Its last changes have mistakes and aren't saved. They go too.",
  ].filter((words) => words !== false);
}

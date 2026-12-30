import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { Screen, WireDisplay, WireRemotes } from "../../formats/types.ts";
import { Button } from "../../ui/button.tsx";
import { Choice } from "../../ui/choice.tsx";
import { Field, Text } from "../../ui/field.tsx";
import type { MenuItem } from "../../ui/menu.tsx";
import { Empty, Note } from "../../ui/note.tsx";
import { Row, Rows } from "../../ui/rows.tsx";
import { Segments } from "../../ui/segments.tsx";
import { Switch } from "../../ui/switch.tsx";
import { type Around, useAround } from "../draw/around.ts";
import { useWhen } from "../draw/when.ts";
import { whoseIs } from "../draw/whose.ts";
import { isEditor } from "../editor.ts";
import { forget, useDeleted } from "../files/deleted.ts";
import type { Own } from "../files/deleted-screens.ts";
import { troubleOf } from "../files/trouble.ts";
import { files, useFile } from "../files/use.ts";
import { go, replace } from "../frame/address.ts";
import { showName } from "../frame/control.ts";
import { DeletedNotes } from "../frame/deleted-notes.tsx";
import { look, useDisplays } from "../frame/displays.ts";
import { useEvery } from "../frame/every.ts";
import { Layout } from "../frame/layout.tsx";
import { say } from "../frame/messages.tsx";
import type { SectionProps } from "../frame/sections.ts";
import { Top } from "../frame/top.tsx";
import { Waiting } from "../frame/waiting.tsx";
import { useScreenDeletion } from "../pick/delete/screen.tsx";
import { again, LetIn, READS, REMOTE } from "../pick/display/let-in.tsx";
import { changed, NOT_SAVED } from "../pick/display/window.ts";
import { ResizeScreen } from "../pick/screen/resize.tsx";
import { startsOf, widgetsOf } from "../pick/screen/starts.tsx";
import { howOf } from "../pick/touch/how.ts";
import { useNumbers, useTouchscreens } from "../pick/touch/server.ts";
import { ask } from "../server.ts";
import styles from "./cards.module.css";
import { Ghost, type Target, useCarry } from "./carry.tsx";
import { give } from "./changes.ts";
import { DisplayCard } from "./display-card.tsx";
import { DisplayDetails } from "./display-details.tsx";
import { DisplayElsewhere } from "./display-elsewhere.tsx";
import { Editors } from "./editors.tsx";
import { LeftNote } from "./left-note.tsx";
import { Arrangements } from "./monitors/arrangements.tsx";
import { NewScreen } from "./new-screen.tsx";
import { inOrder, moved, type Order, useOrder, type View } from "./order.ts";
import { ScreenCard } from "./screen-card.tsx";
import { ScreenDetails } from "./screen-details.tsx";
import { copy, giveScreen, idFor, LONGEST, letRead, MINE, sendAway, showOwn } from "./server.ts";
import { Add } from "./window/add.tsx";
import { Fits, isOther, type Moved } from "./window/fits.tsx";
import { useInstead } from "./window/instead.ts";
import { InsteadNote } from "./window/instead-note.tsx";
import { isClosed, panelOf, usePanels, useTakeover } from "./window/shown-by.ts";
import { nameOf as nameOfTwo, useTwice } from "./window/twice.ts";
import { TwiceNote } from "./window/twice-note.tsx";

const EVERY = 3000;
/** How often it is looked at the touchscreens: while a display's details are open, and for the words on the cards, in ms. */
const [NEAR, FAR] = [1500, 5000];
const FIRST = "fit";
const ORDERS: { value: Order; title: string }[] = [
  { value: "own", title: "Custom order" },
  { value: "name", title: "By name" },
];
const VIEWS = [
  { value: "grid", title: "Grid" },
  { value: "list", title: "List" },
] as const satisfies { value: View; title: string }[];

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
    // Another PC isn't told who else was let in.
    if (isEditor) return;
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
export default function Screens({ rest: [kind, id, asked] }: SectionProps) {
  const around = useAround();
  const when = useWhen();
  const letInOn = (since: string) => when(since, "wholeDay") ?? since;
  const displays = useLastDisplays();
  const [letIn, readRemotes] = useRemotes();
  const remotes = letIn.filter((one) => !one.edits);
  const editors = letIn.filter((one) => one.edits);
  const { file, ...state } = useFile("displays");
  const settings = useFile("settings");
  const layout = useOrder();
  const [typed, setTyped] = useState("");
  const [said, setSaid] = useState("");
  /** The form that lets one in is open: for a new one, or for the one with this id. */
  const [letting, setLetting] = useState<true | string>();
  const [isMaking, setMaking] = useState(false);
  /** The id of the one that gets another size. */
  const [sizing, setSizing] = useState<string>();
  /** The display that went to another monitor, while it is asked about what no longer fits. */
  const [went, setWent] = useState<Moved>();
  const onFit = useCallback(() => setWent(undefined), []);
  const deleted = useDeleted("screens");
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

  // Another PC isn't told.
  const hasPanels = !isEditor && doc?.displays.some((one) => one.panel) === true;
  const touchscreens = useTouchscreens(!isEditor && kind === "display" ? NEAR : hasPanels ? FAR : 0);

  const instead = useInstead(isEditor ? undefined : doc?.displays);
  const takeover = useTakeover(kind === "display" ? id : undefined);
  const seen = usePanels(!isEditor && doc?.displays.some((one) => one.kind !== "window") === true);
  const twice = useTwice(isEditor ? undefined : doc?.displays);

  useNumbers(isEditor ? undefined : file, doc?.displays, touchscreens.now);

  const own = useMemo(() => (around ? ownOf(around) : []), [around]);
  const others = useMemo(() => (around ? othersOf(around) : []), [around]);
  const all = useMemo(() => inOrder(own, layout.order, layout.own), [own, layout.order, layout.own]);
  const starts = useMemo(() => (around ? startsOf(around) : []), [around]);
  const widgets = useMemo(() => (around ? widgetsOf(around) : {}), [around]);
  const taken = useMemo(() => new Set(own.map((one) => one.id)), [own]);

  // One that was deleted elsewhere can come back, and nobody asks for its size then.
  useEffect(() => {
    if (sizing && !taken.has(sizing)) setSizing(undefined);
  }, [sizing, taken]);

  const close = () => go("screens");
  const nameOf = (screen: string) => around?.screens.get(screen)?.doc?.title ?? screen.split("/").pop();
  const usual = settings.doc?.screen ?? FIRST;

  /** Has a display show this one from now on, also when somebody had it show another one for a while. Whether it does. */
  const giveTo = async (display: string, screen: string | undefined): Promise<"shown" | "not" | "gone"> => {
    if (isEditor) {
      const why = await giveScreen(display, screen);
      setSaid(why ?? "");
      void look();
      return why ? "not" : "shown";
    }
    // Those of now: it can have been removed elsewhere since this was drawn, or while it is saved.
    const its = () => file.state().doc?.displays.find((one) => one.id === display);
    const before = its();
    if (!before) return "gone";
    if (before.screen !== screen) {
      const why = await changed(file, give(display, screen));
      // Whatever else is in the way is said above the displays.
      setSaid(why === NOT_SAVED ? "" : why);
      if (why) return "not";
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
    if (how === "gone") say(`${titleOf(display)} is no longer available.`);
    else if (how === "shown" && screen) say(`${titleOf(display)} shows “${nameOf(screen)}”.`);
  };
  /** Says how it went, also when nobody looks at the screens any more. */
  const onMade = async (id: string, title: string, display?: string): Promise<boolean> => {
    const how = display && (await giveTo(display, `${MINE}${id}`));
    if (!display || !how) say(`Created “${title}”.`);
    else if (how === "shown") say(`Created “${title}” on ${titleOf(display)}.`);
    else if (how === "gone") say(`Created “${title}”. ${titleOf(display)} is no longer available.`);
    else say(`Created “${title}”. Select it for ${titleOf(display)} in Screens.`);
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

  const act = async (doing: Promise<string | undefined>, done: string): Promise<boolean> => {
    const why = await doing;
    setSaid(why ?? "");
    if (!why) say(done);
    void look();
    void readRemotes();
    return !why;
  };
  const sendDisplayAway = ({ id, title }: Pick<WireDisplay, "id" | "title">, done = `Unpaired ${title}.`) =>
    act(sendAway(`/api/displays/${id}/key`), done);
  const deletion = useScreenDeletion({
    onSaid: setSaid,
    act,
    onGoing: (gone) => {
      if (kind === "screen" && id === gone) close();
    },
  });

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
  const hasEditors = settings.doc.network?.edit === true;
  const shownOn = (screen: string) =>
    displays.filter((one) => one.screen === `${MINE}${screen}`).map(({ title }) => title);
  const duplicate = async ({ id: from, title }: Own) => {
    const waits = await files.save("screens", from);
    if (waits) {
      const why = waits.is === "refused" ? "recent changes contain errors." : "recent changes couldn't be saved.";
      return setSaid(`Couldn't duplicate “${title}”. ${why}`);
    }
    const next = `${title.slice(0, LONGEST - 5)} copy`;
    const to = idFor(next, taken);
    const made = copy(to, `${MINE}${from}`, next).then((not) => not?.say);
    if (await act(made, `Created “${next}”.`)) go("screens", "screen", to);
  };
  const onDisplays = (one: string): MenuItem[] =>
    displays.map((display) => ({
      // Not its own id alone: a display can be called as another row of a menu is.
      id: `on ${display.id}`,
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
      { id: "size", title: "Resize…", icon: "monitor", off: !one.doc, onChoose: () => setSizing(one.id) },
      ...(displays.length > 0 ? (["line"] as const) : []),
      ...onDisplays(one.id).map((item) => (item === "line" ? item : { ...item, title: `Show on ${item.title}` })),
      ...(canOrder ? (["line"] as const) : []),
      ...(canOrder ? [move("Move before", all[at - 1]), move("Move after", all[at + 1])] : []),
      "line",
      { id: "delete", title: "Delete", icon: "trash", bad: true, onChoose: () => void deletion.remove(one, around) },
    ];
  };

  const onMoved = (next: Moved) => {
    say(`“${next.before.title}” is on ${next.monitor.title || "the other monitor"} now.`);
    if (isOther(next)) setWent(next);
  };
  const fits = () => {
    const its = doc.displays.find((one) => one.id === went?.before.id);
    if (!went || !its) return null;
    const shown = its.screen ?? displays.find((one) => one.id === its.id)?.screen;
    const screen = own.find((one) => `${MINE}${one.id}` === shown);
    return (
      <Fits
        moved={went}
        own={its}
        screen={screen?.doc && { id: screen.id, doc: screen.doc }}
        widgets={widgets}
        shownOn={screen ? shownOn(screen.id) : []}
        onTouch={() => {
          setWent(undefined);
          go("screens", "display", its.id, "anew");
        }}
        onClose={onFit}
      />
    );
  };
  // Of several displays without a monitor nobody knows which it is for: each says it in its details.
  const [only, another] = instead.all;
  const newOne = another || (kind === "display" && id === only?.own.id) ? undefined : only;

  const detailsOf = () => {
    if (kind === "screen" && id && taken.has(id)) {
      const one = own.find((screen) => screen.id === id) as Own;
      return (
        <ScreenDetails
          id={id}
          shownOn={shownOn(id)}
          displays={onDisplays(id)}
          onSize={() => setSizing(id)}
          onCopy={() => void duplicate(one)}
          onDelete={() => void deletion.remove(one, around)}
          onClose={close}
        />
      );
    }
    const display = kind === "display" && displays.find((one) => one.id === id);
    const its = display && doc.displays.find((one) => one.id === id);
    if (!display || !its) return undefined;
    const screen = its.screen ?? display.screen;
    const mine = screen?.startsWith(MINE) && taken.has(screen.slice(MINE.length));
    const onEdit = mine && screen ? () => go("edit", screen.slice(MINE.length), display.page) : undefined;
    const onShow = (next: string | undefined) => void show(display.id, next);
    if (isEditor)
      return <DisplayElsewhere {...{ display, onShow }} screens={choices} onEdit={onEdit} onClose={close} />;
    return (
      <DisplayDetails
        display={display}
        own={its}
        file={file}
        screens={choices}
        pages={(screen && around.screens.get(screen)?.doc?.pages) || display.pages}
        touchscreens={touchscreens}
        seen={seen}
        takeover={takeover}
        asked={asked}
        instead={instead.all.find((one) => one.own.id === display.id)}
        onNotInstead={() => instead.all.filter((one) => one.own.id === display.id).forEach(instead.dismiss)}
        onInsteadOver={() => instead.all.filter((one) => one.own.id === display.id).forEach(instead.end)}
        onMoved={onMoved}
        onShow={onShow}
        onEdit={onEdit}
        onSendAway={() =>
          void sendDisplayAway(display, its.kind === "window" ? `Closed the window for ${display.title}.` : undefined)
        }
        onLetIn={() => setLetting(again(display.id))}
        onClose={close}
      />
    );
  };
  const choices = [
    ...all.map((one) => ({
      value: `${MINE}${one.id}`,
      title: one.doc?.template ? `${one.title} (a template)` : one.title,
    })),
    ...others.map(({ name, doc: { title } }) => {
      const whose = whoseIs(name, around);
      return { value: name, title: `${title} (${whose.charAt(0).toLowerCase()}${whose.slice(1)})` };
    }),
  ];
  const windows = new Set(doc.displays.filter((one) => one.kind === "window").map((one) => one.id));
  const touchOf = ({ id, connections }: WireDisplay) => {
    const its = doc.displays.find((one) => one.id === id);
    return its && howOf(its, touchscreens.now, when, connections > 0);
  };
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
        {!isEditor && <Add file={file} onCode={() => setLetting(true)} />}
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
              <DeletedNotes all={deleted} onBack={deletion.takeBack} onClose={forget} />
            </div>
          )}
          <section>
            <div className={styles.head}>
              <h2>Displays</h2>
              {!isEditor && live > 0 && <Button onClick={() => void showName()}>Identify displays</Button>}
            </div>
            {displays.length === 0 ? (
              <Empty icon="monitor" title="No display yet">
                <p>
                  {isEditor
                    ? "Add displays on the PC running Sidegrid."
                    : "A display is a monitor of this PC, a page in Rust Panel, or a browser, such as one on a tablet. Select “Add a display” and choose its type."}
                </p>
              </Empty>
            ) : (
              <>
                {!isEditor && <LeftNote displays={displays} windows={windows} others={hasOthers} />}
                {twice.all.map((one) => (
                  <div key={nameOfTwo(one)} className={styles.left}>
                    <TwiceNote
                      twice={one}
                      onClose={() => sendDisplayAway(one.window, `Closed the window for ${one.window.title}.`)}
                      onMeant={() => twice.dismiss(one)}
                    />
                  </div>
                ))}
                {newOne && (
                  <div className={styles.left}>
                    <InsteadNote
                      isNamed
                      instead={newOne}
                      file={file}
                      onNo={() => instead.dismiss(newOne)}
                      onOver={() => instead.end(newOne)}
                      onMoved={onMoved}
                    />
                  </div>
                )}
                <div className={styles.grid}>
                  {displays.map((display) => (
                    <DisplayCard
                      key={display.id}
                      display={display}
                      isWindow={windows.has(display.id)}
                      isTaken={
                        isClosed(display.id, seen) && doc.displays.some((one) => one.id === display.id && one.taken)
                      }
                      isInRustPanel={!windows.has(display.id) && panelOf(display.id, seen) !== undefined}
                      screen={display.screen ? around.screens.get(display.screen)?.doc : undefined}
                      on={kind === "display" && id === display.id}
                      isOver={isOver("display", display.id)}
                      touch={touchOf(display)}
                      isTwice={twice.all.some(({ window, page }) => [window.id, page.id].includes(display.id))}
                      onChoose={() => go("screens", "display", display.id)}
                      onTouch={() => go("screens", "display", display.id, "touch")}
                    />
                  ))}
                </div>
                {!isEditor && (
                  <div className={styles.usual}>
                    <Field label="Default screen for unassigned displays" across>
                      <Choice
                        value={usual}
                        options={[{ value: FIRST, title: "First available screen" }, ...choices]}
                        onChange={({ target: { value } }) =>
                          settings.file.change((now) => ({ ...now, screen: value === FIRST ? undefined : value }))
                        }
                      />
                    </Field>
                  </div>
                )}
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
                    aria-label="Sort by"
                    value={layout.order}
                    options={ORDERS}
                    onChange={(event) => layout.setOrder(event.target.value as Order)}
                  />
                  <Segments label="View" options={VIEWS} value={layout.view} onValue={layout.setView} />
                </>
              )}
            </div>
            {own.length === 0 ? (
              <Empty icon="screens" title="No screens yet">
                <p>Create a screen to organise pages and widgets for your display.</p>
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
          {!isEditor && <Arrangements />}
          {editors.length > 0 && (
            <Editors
              editors={editors}
              isOn={hasEditors}
              letIn={letInOn}
              onSendAway={({ id, title }) =>
                void act(sendAway(`/api/remotes/${id}`), `Revoked editing access for ${title}.`)
              }
            />
          )}
          {(!isEditor || remotes.length > 0) && (
            <section data-help="remotes">
              <div className={styles.head}>
                <h2>Remotes</h2>
                {!isEditor && (
                  <Button icon="pointer" onClick={() => setLetting(REMOTE)}>
                    Connect a Stream Deck or another remote
                  </Button>
                )}
              </div>
              <p className={styles.remotes}>
                Remotes can change screens and brightness, switch or lock pages, control the island, reload displays and
                manage alerts. They receive screen, display, page and alert names, current assignments and pending alert
                and agent counts. Reading values requires separate permission.
              </p>
              {remotes.length > 0 && (
                <Rows label="Remotes">
                  {remotes.map((remote) => (
                    <Row
                      key={remote.id}
                      title={remote.title}
                      state={remote.connected ? "ok" : "none"}
                      about={
                        remote.left === undefined
                          ? `${remote.connected ? "Connected" : "Disconnected"}, paired on ${letInOn(remote.since)}`
                          : `Pair again. Replace port ${remote.left} with ${location.port} in the remote's address. Enter its code using the same name.`
                      }
                      actions={
                        <Button
                          aria-label={`Unpair ${remote.title}`}
                          onClick={() => void act(sendAway(`/api/remotes/${remote.id}`), `Unpaired ${remote.title}.`)}
                        >
                          Unpair
                        </Button>
                      }
                    >
                      {remote.left === undefined && (
                        <Field {...READS} across>
                          <Switch
                            checked={remote.reads}
                            onChange={({ target: { checked } }) =>
                              void act(
                                letRead(remote.id, checked),
                                `${remote.title} ${checked ? "can now read values" : "can no longer read values"}.`,
                              )
                            }
                          />
                        </Field>
                      )}
                    </Row>
                  ))}
                </Rows>
              )}
            </section>
          )}
        </div>
      </Layout>
      {carry.carried && <Ghost carried={carry.carried} words={wordsFor(carry.carried.title, carry.over, displays)} />}
      {letting && (
        <LetIn
          displays={[...displays]}
          screens={choices}
          others={hasOthers}
          editors={hasEditors}
          which={letting === true ? undefined : letting}
          onClose={() => setLetting(undefined)}
          onDone={(what, _, isOpen) => {
            if (isOpen) setLetting(undefined);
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
      {sizing && taken.has(sizing) && (
        <ResizeScreen id={sizing} widgets={widgets} shownOn={shownOn(sizing)} onClose={() => setSizing(undefined)} />
      )}
      {fits()}
      {deletion.question}
    </>
  );
}

/** What happens when it is let go here. */
function wordsFor(title: string, over: Target | undefined, displays: readonly WireDisplay[]): string {
  const display = over?.kind === "display" && displays.find(({ id }) => id === over.id);
  return display ? `Show “${title}” on ${display.title}` : title;
}

import { useCallback, useEffect, useMemo, useReducer, useRef, useState } from "react";
import { Button } from "../../ui/button.tsx";
import { Empty } from "../../ui/note.tsx";
import { type Around, useAround } from "../draw/around.ts";
import { clashes, colorsOf } from "../draw/behind.ts";
import { type AsDisplay, useDrawn } from "../draw/drawn.ts";
import { keepOpen, lastOpen, type OwnScreen, ownOf } from "../draw/own.ts";
import { useWorn } from "../draw/worn.ts";
import { isEditor } from "../editor.ts";
import type { State } from "../files/document.ts";
import { useFile } from "../files/use.ts";
import { inWords } from "../form/words.ts";
import { go, replace } from "../frame/address.ts";
import { isKey } from "../frame/keys/list.ts";
import { TEXTS, useKeys } from "../frame/keys.ts";
import { Layout } from "../frame/layout.tsx";
import { say } from "../frame/messages.tsx";
import type { SectionProps } from "../frame/sections.ts";
import { Top } from "../frame/top.tsx";
import { Waiting } from "../frame/waiting.tsx";
import { useThemeDeletion } from "../pick/delete/theme.tsx";
import { Themes } from "../pick/theme/themes.tsx";
import { Agent } from "./agent.tsx";
import { Canvas } from "./canvas.tsx";
import { noChanges } from "./changes.ts";
import {
  areOff,
  backsOf,
  type Choice,
  change,
  choiceOf,
  hasBack,
  listed,
  type Put,
  type Where,
  wear,
  wornOn,
} from "./choice.ts";
import { Copy } from "./copy.tsx";
import type { Theming } from "./editing.ts";
import { Line } from "./line.tsx";
import { Look } from "./look.tsx";
import { Others, saveAll } from "./others.tsx";
import { Panel } from "./panel.tsx";
import type { PartName } from "./parts.ts";
import styles from "./section.module.css";
import { Steps } from "./steps.ts";
import { Trying } from "./trying.tsx";

/** As a display that nothing was set for draws it. */
const USUAL: AsDisplay = {};
const toScreens = <Button onClick={() => go("screens")}>Go to Screens</Button>;

/** The address names the screen and the page: `#theme/desk/main`. Without a screen it is the one that was open last, here or in Edit. */
export default function Theme({ rest: [id, page, brought] }: SectionProps) {
  const around = useAround();
  const screens = useMemo(() => around && ownOf(around), [around]);
  useEffect(() => {
    const last = id ? undefined : screens && lastOpen(screens);
    if (last) replace("theme", ...last);
  }, [id, screens]);
  if (around && screens && id)
    return <Opened key={id} id={id} page={page} brought={brought} around={around} screens={screens} />;
  if (screens?.length !== 0) return <Nothing />;
  return (
    <Nothing title="No screens yet">
      <p>Create a screen in Screens to preview a theme.</p>
    </Nothing>
  );
}

/** Instead of the page, with a title. Without one it is on its way. */
function Nothing({ title, children }: { title?: string; children?: React.ReactNode }) {
  return (
    <>
      <Top title="Theme" />
      <Layout>
        {title ? (
          <Empty icon="palette" title={title}>
            {children}
            {toScreens}
          </Empty>
        ) : (
          <Waiting />
        )}
      </Layout>
    </>
  );
}

/** Says what a document has to say from now on. Of old work the top line asks. */
function useSaid(said: State<object>["said"], of: string) {
  const heard = useRef({ said, of });
  useEffect(() => {
    const before = heard.current;
    heard.current = { said, of };
    if (before.of === of && said && said !== before.said && said.about !== "old") say(said.text);
  }, [said, of]);
}

interface Props {
  id: string;
  /** What the address says. It can be one that isn't there any more. */
  page: string | undefined;
  /** A theme to try, asked for from somewhere else. */
  brought: string | undefined;
  around: Around;
  screens: OwnScreen[];
}

/** What was chosen to be made or done, and is asked about. */
type Asks = "copy" | "others" | "agent" | "new";

function Opened({ id, page: asked, brought, around, screens }: Props) {
  const own = useFile("screens", id);
  const { doc: screen, file } = own;
  const [steps] = useState(() => new Steps());
  const [, redraw] = useReducer((count: number) => count + 1, 0);
  /** A theme that is seen here, and is in no file and on no display. */
  const [tried, setTried] = useState<Choice>();
  const [scope, setScope] = useState<Where>();
  /** Whether the user's own background stays. Undefined: when it goes with the theme. */
  const [asksBack, setKeepsBack] = useState<boolean>();
  const [part, setPart] = useState<PartName>();
  const [asks, setAsks] = useState<Asks>();
  /** A theme that was just made, and is worn or tried as soon as it is listed. `on`: what wears it, whatever is open by then. */
  const [coming, setComing] = useState<{ name: string; said?: string; on?: { where: Where; page: string } }>();
  /** The details have the focus next: what was pressed in them is gone. */
  const takesFocus = useRef(false);
  useEffect(() => {
    if (brought === undefined) return;
    setComing({ name: brought });
    replace("theme", id, asked ?? "");
  }, [brought, id, asked]);

  const last = useRef<string>(undefined);
  // One that was only tried is seen no more. What wears it is drawn in Classic, and the details say so.
  const deletion = useThemeDeletion((name) => tried?.use === name && leave());
  const byId = (page?: string) => screen?.pages.find((one) => one.id === page);
  const page = byId(asked) ?? byId(last.current) ?? screen?.pages[0];
  const where: Where = scope ?? (page?.theme === undefined ? "screen" : "page");
  const leave = useCallback(() => {
    setTried(undefined);
    setScope(undefined);
    setKeepsBack(undefined);
  }, []);
  // biome-ignore lint/correctness/useExhaustiveDependencies: only another page is news to it.
  useEffect(() => {
    if (!page) return;
    // What was tried for one page isn't for another.
    if (last.current !== undefined && last.current !== page.id && (!tried || where === "page")) leave();
    last.current = page.id;
    keepOpen(id, page.id);
  }, [id, page?.id]);

  const choice = tried ?? (screen ? wornOn(screen, page) : choiceOf("sidegrid/classic"));
  const changes = useFile("changes", choice.use, noChanges(choice.use));
  const theme = around.themes.get(choice.use)?.doc;
  const colors = theme && colorsOf(theme, choice.palette, changes.doc);
  const isOff = areOff(screen && page ? backsOf(screen, page, where) : [], (back) => clashes(back, colors));
  const keepsBack = asksBack ?? !isOff;
  const put: Put | undefined = tried && page && { choice: tried, where, page: page.id, dropsBack: !keepsBack };
  // biome-ignore lint/correctness/useExhaustiveDependencies: `put` is made of these.
  const shown = useMemo(
    () => (put && screen && wear(put)(screen)) ?? screen,
    [screen, tried, where, page?.id, keepsBack],
  );
  const drawn = useDrawn(shown, USUAL);
  useSaid(own.said, id);
  useSaid(changes.said, choice.use);

  const turn = (to: "undo" | "redo") => {
    // Trying is what was done last.
    if (tried) return to === "undo" ? leave() : undefined;
    steps.turn(to, changes.file);
    setScope(undefined);
    redraw();
  };
  const choosePart = useCallback((next: PartName | undefined, isByForm: boolean) => {
    takesFocus.current = isByForm;
    setPart(next);
  }, []);
  // biome-ignore lint/correctness/useExhaustiveDependencies: for another part they are others.
  useEffect(() => {
    if (takesFocus.current) document.querySelector<HTMLElement>('aside[aria-label="Details"]')?.focus();
    takesFocus.current = false;
  }, [part]);
  useKeys((event) => {
    if (isKey(event, "back")) {
      if (part) choosePart(undefined, false);
      else if (tried) leave();
      return;
    }
    const done = isKey(event, "redo") ? "redo" : isKey(event, "undo") ? "undo" : undefined;
    if (!done) return;
    event.preventDefault();
    turn(done);
  }, TEXTS);

  const titleOf = (name: string) => around.themes.get(name)?.doc?.title ?? inWords(name.slice(name.indexOf("/") + 1));
  // biome-ignore lint/correctness/useExhaustiveDependencies: it is done once, when the theme is there.
  useEffect(() => {
    if (!coming || !page || !around.themes.get(coming.name)?.doc) return;
    setComing(undefined);
    if (!coming.on) {
      setPart(undefined);
      return setTried({ use: coming.name });
    }
    steps.change(
      file,
      change(coming.on.where, coming.on.page, (now) => ({ ...now, use: coming.name })),
    );
    redraw();
    if (coming.said) say(coming.said);
  }, [coming, around]);

  if (!screen || !page || !drawn) {
    if (own.is === "missing")
      return (
        <Nothing title="Screen unavailable">
          <p>It may have been renamed or deleted. Check Screens.</p>
        </Nothing>
      );
    if (own.is === "broken")
      return (
        <Nothing title="This screen can't be opened">
          <p>{own.why ?? "Can't read the screen file. Check the file or restore a backup."}</p>
        </Nothing>
      );
    return <Nothing />;
  }

  const onTheme = (name: string) => {
    const now = wornOn(screen, page);
    // One page alone wears it, and that isn't the same when it is for the whole screen.
    if (name === now.use && !(where === "screen" && page.theme !== undefined)) return leave();
    setPart(undefined);
    const ofScreen = choiceOf(screen.theme);
    setTried(name === now.use ? now : name === ofScreen.use ? ofScreen : { use: name });
    setScope(where);
  };
  const onWhere = (to: Where) => {
    // That the page wears what the screen does takes its own theme away: so it is seen first, and then kept or not.
    if (!tried && to === "screen" && page.theme !== undefined) {
      setPart(undefined);
      setTried(choiceOf(screen.theme));
    }
    if (tried && to === "page" && page.theme !== undefined && tried.use === choiceOf(screen.theme).use) return leave();
    setScope(to);
  };
  const theming: Theming = {
    id,
    screen,
    page,
    around,
    drawn,
    choice,
    isTried: tried !== undefined,
    where,
    title: titleOf(choice.use),
    theme,
    worn: undefined,
    why: undefined,
    changes: changes.doc,
    dropBack:
      !tried && isOff
        ? () => {
            steps.change(file, wear({ choice, where, page: page.id, dropsBack: true }));
            redraw();
          }
        : undefined,
    isLost: changes.is === "broken",
    setChanges: (to, how) => {
      steps.change(changes.file, to, how);
      redraw();
    },
    setScreen: (to, how) => {
      steps.change(file, to, how);
      redraw();
    },
    setChoice: (to, how) => {
      if (tried) return setTried(to(tried));
      steps.change(file, change(where, page.id, to), how);
      redraw();
    },
  };
  const keep = () => {
    if (!put) return;
    steps.change(file, wear(put));
    leave();
    say(`${theming.title} is on ${where === "screen" ? `the screen ${screen.title}` : `the page ${page.title}`} now.`);
  };
  const isPartOpen = part !== undefined && !tried;
  return (
    <>
      <Line
        {...{ id, screen, screens, own, changes }}
        page={page.id}
        theme={choice.use}
        can={{
          undo: tried !== undefined || steps.can("undo", changes.file),
          redo: !tried && steps.can("redo", changes.file),
        }}
        onTurn={turn}
        onDelete={
          choice.use.startsWith("mine/") && around.themes.has(choice.use)
            ? () => void deletion.remove(choice.use, theming.title, around)
            : undefined
        }
      />
      <Layout
        isCanvas
        list={
          <>
            <div className={styles.first}>
              {!isEditor && <Button onClick={() => setAsks("new")}>Create with an agent</Button>}
            </div>
            {deletion.notes}
            <Themes
              themes={around.themes}
              known={around.known}
              shown={choice}
              worn={wornOn(screen, page).use}
              onTheme={onTheme}
            />
          </>
        }
        details={
          <Worn theming={theming}>
            {(theming) =>
              isPartOpen ? (
                <Look theming={theming} part={part} onClose={() => choosePart(undefined, true)} />
              ) : (
                <Panel theming={theming} onWhere={onWhere} onPart={(next) => choosePart(next, true)} onAsk={setAsks} />
              )
            }
          </Worn>
        }
        detailsOf={isPartOpen ? `part ${part}` : "theme"}
      >
        <Canvas
          name={`mine/${id}`}
          drawn={drawn}
          page={page}
          part={isPartOpen ? part : undefined}
          onPart={tried ? undefined : (next) => choosePart(next, false)}
        >
          {tried && (
            <Trying
              title={theming.title}
              where={where}
              keepsBack={hasBack(screen, page, where) ? keepsBack : undefined}
              onBack={setKeepsBack}
              onKeep={theming.theme && keep}
              onLeave={leave}
            />
          )}
        </Canvas>
      </Layout>
      {deletion.question}
      {asks === "copy" && (
        <Copy
          theming={theming}
          onClose={() => setAsks(undefined)}
          onMade={({ name, lacks }, title) => {
            setAsks(undefined);
            if (lacks) say(`Saved ${title} without these changes. ${lacks}`);
            else setComing({ name, said: `Saved and applied ${title}.`, on: { where, page: page.id } });
          }}
        />
      )}
      {asks === "others" && (
        <Others
          theming={theming}
          onClose={() => setAsks(undefined)}
          onPut={async (all) => {
            const step = steps.changeAll(all, wear({ choice, where: "screen", page: "" }));
            const left = await saveAll(all);
            steps.without(
              step,
              left.map(({ file }) => file),
            );
            redraw();
            if (left.length > 0) return left;
            setAsks(undefined);
            const names = listed(all.map((one) => one.state().doc?.title ?? ""));
            say(`Applied ${theming.title} to ${names}. Press Ctrl+Z to undo.`);
            return left;
          }}
        />
      )}
      {(asks === "agent" || asks === "new") && (
        <Agent
          own={asks === "agent" ? { name: choice.use, title: theming.title } : undefined}
          around={around}
          onMade={(name) => setComing({ name })}
          onClose={() => setAsks(undefined)}
        />
      )}
    </>
  );
}

/** Asks what the theme comes to, which needs the page as it is drawn. */
function Worn({ theming, children }: { theming: Theming; children: (theming: Theming) => React.ReactNode }) {
  const { worn, why } = useWorn(theming.choice, theming.drawn);
  return children({ ...theming, worn, why });
}

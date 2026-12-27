import { type ReactNode, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { Button } from "../../ui/button.tsx";
import { Note } from "../../ui/note.tsx";
import { useAround } from "../draw/around.ts";
import { arrange } from "../draw/arrange/arrange.ts";
import { makeNew, showOn } from "../draw/arrange/make.ts";
import { ownOf } from "../draw/own.ts";
import { awayWith, useOnItsWay } from "../files/on-its-way.ts";
import { useFile } from "../files/use.ts";
import { MINE } from "../files/whole.ts";
import { go } from "../frame/address.ts";
import { inApp } from "../frame/app.ts";
import { lookUntil, useDisplays } from "../frame/displays.ts";
import { type FirstStart, firstStartIsOver, readFirstStart } from "../frame/first-start.ts";
import { say } from "../frame/messages.tsx";
import { Top } from "../frame/top.tsx";
import { leave } from "../frame/unsaved.tsx";
import { Waiting } from "../frame/waiting.tsx";
import { theLive } from "../live.ts";
import { holderOf, monitorOf, whyNone } from "../pick/display/window.ts";
import { monitorsOf, type Sized, useMonitors } from "../pick/screen/sizes.tsx";
import { startsOf, widgetsOf } from "../pick/screen/starts.tsx";
import { SENSORS, useStates } from "../pick/sensors/states.ts";
import { onServer } from "../server.ts";
import { Came } from "./came.tsx";
import { type Chosen, NOTHING, sizeOf, THIS_PC } from "./chosen.ts";
import { Display } from "./display.tsx";
import styles from "./first-run.module.css";
import { Ready } from "./ready.tsx";
import { Made, StartWith } from "./start.tsx";
import { Values } from "./values.tsx";
import { Welcome } from "./welcome.tsx";

const STEPS = [
  {
    title: "Welcome",
    head: "Welcome to Sidegrid",
    lead: "In a few steps you have a screen with live values on a display.",
  },
  { title: "Your values", head: "Your values", lead: "Sidegrid looks for what gives values on this PC." },
  { title: "Your display", head: "Your display", lead: "Where do you want to see your screen?" },
  {
    title: "Start with",
    head: "Start with",
    lead: "Choose a screen that is ready, or an empty one. The pictures have made-up values, your display shows your own.",
  },
  { title: "Ready", head: "Ready", lead: "" },
] as const;
const [WELCOME, VALUES, DISPLAY, START, READY] = [0, 1, 2, 3, 4];

/** What has something to show at once: with sensors the PC itself, and without them the time. */
const FIRST = { sensors: "sidegrid/pc", none: "sidegrid/clock" };

/** What the server knows of it. Whoever leaves is through. */
function useKnown(): FirstStart | undefined {
  const [known, setKnown] = useState<FirstStart>();
  useEffect(() => {
    let isOver = false;
    const stop = onServer(async () => {
      const now = await readFirstStart();
      if (now && !isOver) setKnown((before) => before ?? now);
    });
    return () => {
      isOver = true;
      stop();
      firstStartIsOver();
    };
  }, []);
  return known;
}

/** From nothing to a screen on a display. Each step can be passed over, and what is done stays when the rest is left. */
export default function FirstRun() {
  const known = useKnown();
  const isFirst = known?.first === true;
  const around = useAround();
  const now = useDisplays();
  const monitors = useMonitors();
  const states = useStates();
  const { file, ...stored } = useFile("displays");
  const settings = useFile("settings");
  const [at, setAt] = useState(WELCOME);
  const [picked, setChosen] = useState(NOTHING);
  const [made, setMade] = useState<{ id: string; title: string }>();
  const [said, setSaid] = useState("");
  const { isBusy, isAway, isHeld, isOpen, begin, onAway, end } = useOnItsWay();
  const head = useRef<HTMLHeadingElement>(null);
  const page = useRef<HTMLElement>(null);
  // The keys and a screen reader begin with what the step is about.
  // biome-ignore lint/correctness/useExhaustiveDependencies: again for each step.
  useLayoutEffect(() => {
    page.current?.scrollTo(0, 0);
    head.current?.focus();
  }, [at]);
  // A backup was put back, here or in Settings: everything is there.
  useEffect(() => theLive().on("restored", () => go("screens")), []);

  const put = (more: Partial<Chosen>) => setChosen((before) => ({ ...before, ...more }));
  const displays = now === "gone" || now === undefined ? undefined : now;
  const kept = stored.doc?.displays ?? [];
  const sizes = monitorsOf(monitors);
  /** How large one of these is: as its monitor when it is a window, and else as what it shows now is made for. */
  const sizeOn = (id: string | undefined): Sized | undefined => {
    const own = id && displays?.find((one) => one.id === id);
    if (!own) return undefined;
    const window = kept.find((one) => one.id === id && one.kind === "window");
    // A page is most likely on the monitor whose name it has.
    const monitor = sizes.find((one) => (window ? monitorOf(window, sizes) === one : one.title === own.title));
    if (monitor) return monitor;
    const size = own.screen && around?.screens.get(own.screen)?.doc?.size;
    return size ? { id: "display", title: own.title, width: size.width, height: size.height } : undefined;
  };
  const only = isFirst && displays?.length === 1 ? displays[0] : undefined;
  const onlyWindow = kept.find(({ id, kind }) => id === only?.id && kind === "window");
  /** Its window says where it is. A page is most likely on the monitor whose name it has. */
  const its = sizes.find((one) => (onlyWindow ? monitorOf(onlyWindow, sizes) === one : one.title === only?.title));
  /** After a first start that was cut off, the display it opened is there. Another device has a name of its own. */
  const left = its || onlyWindow || only?.title === THIS_PC ? only?.id : undefined;
  const on = sizeOn(picked.display && !picked.ours.includes(picked.display) ? picked.display : undefined);
  const usualSize = picked.where === "here" && !on ? its?.id : undefined;
  const chosen: Chosen = { ...picked, size: picked.size ?? usualSize, on };
  const size = sizeOf(chosen, sizes);
  /** The monitor that is chosen, and in the app the one that Sidegrid can open a window on. */
  const monitor = chosen.where === "here" ? sizes.find(({ id }) => id === size.id) : undefined;
  const target = inApp && monitor && !whyNone(monitor) ? monitor : undefined;
  const holder = target && holderOf(target, kept, sizes);
  /** A window made here is moved, not made again. One of somebody's own is only taken when they say so. */
  const itsWindow = kept.find(({ id, kind }) => kind === "window" && (picked.ours.includes(id) || id === left));
  const isFree = !holder || holder.id === itsWindow?.id;
  const taken = chosen.display || (target && isFree ? itsWindow?.id : undefined);
  const which = chosen.where === "later" ? "" : taken || (chosen.display ?? left);
  const display = displays?.find(({ id }) => id === which);
  const isOurs = display !== undefined && (chosen.ours.includes(display.id) || display.id === left);

  const { width, height } = size;
  const starts = useMemo(() => (around ? startsOf(around) : []), [around]);
  const widgets = useMemo(() => (around ? widgetsOf(around) : {}), [around]);
  const usual = states[SENSORS]?.state === "ok" ? FIRST.sensors : FIRST.none;
  const start = starts.find(({ name }) => name === (chosen.from ?? usual));
  const found = useMemo(() => start && arrange(start.doc, { width, height }, widgets), [start, width, height, widgets]);

  const show = async (screen: string) => {
    if (!display || display.screen === MINE + screen) return;
    file.change(showOn(display.id, screen));
    // The next step says what the display shows.
    if (await file.flush())
      await lookUntil((all) => all.some((one) => one.id === display.id && one.screen === MINE + screen));
  };
  const makeIt = async () => {
    if (!around) return;
    const title = start?.doc.title ?? "My screen";
    begin();
    setSaid("");
    const taken = ownOf(around).map(({ id }) => id);
    const size = { width, height };
    const result = await makeNew({ start, title, size, widgets, taken, theme: chosen.theme, onAway });
    if ("why" in result) {
      if (!isOpen.current) return say(`“${title}” isn't made: ${result.why}`);
      end();
      return setSaid(`It isn't made: ${result.why}`);
    }
    setMade({ id: result.id, title });
    await show(result.id);
    if (!isOpen.current) return say(`“${title}” is made.`);
    end();
    setAt(READY);
  };
  /** An address of the sensor program can be typed and not saved. */
  const move = (to: number) => void leave(() => setAt(to));
  const next = async () => {
    setSaid("");
    if (at === START && !made) return makeIt();
    if (at === READY) return made ? go("edit", made.id) : go("screens");
    if (at === DISPLAY && made) await show(made.id);
    move(at + 1);
  };

  const step = (): ReactNode => {
    if (at === WELCOME) return <Welcome earlier={isFirst ? known.earlier : undefined} />;
    if (at === READY)
      return (
        <Ready
          {...{ around, made, display }}
          isWindow={kept.some((one) => one.id === which && one.kind === "window")}
        />
      );
    if (!around) return <Waiting />;
    if (at === VALUES) return <Values around={around} />;
    if (at === START && made) return <Made id={made.id} around={around} />;
    if (!displays || !monitors || !stored.doc) return <Waiting />;
    if (at === DISPLAY)
      return (
        <Display
          {...{ chosen, put, displays, display, isOurs, file, target }}
          holder={isFree ? undefined : holder}
          monitors={sizes}
          others={settings.doc?.network?.others === true}
          made={made?.id}
        />
      );
    return (
      <StartWith
        {...{ around, starts, widgets, start, found }}
        size={{ width, height }}
        usual={usual}
        onFrom={(from) => put({ from, theme: undefined })}
        theme={chosen.theme}
        onTheme={(theme) => put({ theme })}
      />
    );
  };
  const isMaking = at === START && !made;
  const isStuck = isMaking && (!around || !displays || !monitors || !stored.doc || (found && "why" in found));
  const words = () => {
    if (at === WELCOME) return "Begin";
    if (isMaking) return isBusy ? "One moment" : "Make it";
    if (at === READY) return made ? "Open it in Edit" : "Go to Screens";
    return "Next";
  };
  const { head: title, lead } = STEPS[at] as (typeof STEPS)[number];
  if (known?.came && !isFirst) return <Came came={known.came} earlier={known.earlier} />;
  return (
    <>
      <Top title="First start">
        <Button kind="bare" disabled={isHeld} onClick={() => go("screens")}>
          Close the first start
        </Button>
      </Top>
      <div className={styles.run}>
        <ol className={styles.bar} aria-label="Steps">
          {STEPS.map((one, i) => (
            <li key={one.title} aria-current={i === at ? "step" : undefined} data-done={i < at || undefined}>
              <i aria-hidden="true">{i + 1}</i>
              {one.title}
            </li>
          ))}
        </ol>
        <main className={styles.page} ref={page} tabIndex={-1}>
          <div className={styles.inner}>
            <header>
              <h2 ref={head} tabIndex={-1} aria-label={`Step ${at + 1} of ${STEPS.length}: ${title}`}>
                {title}
              </h2>
              {lead && <p className={styles.dim}>{lead}</p>}
            </header>
            {step()}
          </div>
        </main>
        <footer className={styles.foot}>
          {(said || isAway) && <Note kind="alert">{said || awayWith("the screen")}</Note>}
          <div>
            {at > WELCOME && (
              <Button icon="left" disabled={isBusy} onClick={() => move(at - 1)}>
                Back
              </Button>
            )}
            <span />
            {isMaking && (
              <Button disabled={isBusy} onClick={() => setAt(READY)}>
                Skip
              </Button>
            )}
            <Button kind="main" disabled={isBusy || isStuck} onClick={() => void next()}>
              {words()}
            </Button>
          </div>
        </footer>
      </div>
    </>
  );
}

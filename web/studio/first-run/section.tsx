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
    lead: "Set up a screen and show live data on a display.",
  },
  { title: "Your values", head: "Your values", lead: "Sidegrid is checking this PC for data sources." },
  { title: "Your display", head: "Your display", lead: "Where do you want to see your screen?" },
  {
    title: "Start with",
    head: "Start with",
    lead: "Choose a template or start blank. Previews use sample data. Your display uses live data.",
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
  /**
   * For a display that is on its way. Once it is there it is one of ours, and it is the one that is chosen, unless something else was chosen
   * in the meantime.
   */
  const awaits = () => {
    const { where, size, display } = picked;
    return (id: string, isThere = true) =>
      setChosen((now) => {
        const isMeant = isThere && now.where === where && now.size === size && now.display === display;
        return { ...now, ours: [...now.ours, id], ...(isMeant && { display: id }) };
      });
  };
  const displays = now === "gone" || now === undefined ? undefined : now;
  const kept = stored.doc?.displays ?? [];
  const sizes = monitorsOf(monitors);
  /** The monitor of this PC that one of these is on, as far as anybody knows. How large another device is nobody does. */
  const sizeOn = (id: string | undefined): Sized | undefined => {
    const own = id && displays?.find((one) => one.id === id);
    if (!own) return undefined;
    const window = kept.find((one) => one.id === id && one.kind === "window");
    // A page is most likely on the monitor whose name it has.
    return sizes.find((one) =>
      window ? monitorOf(window, sizes) === one : picked.where === "here" && one.title === own.title,
    );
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
      if (!isOpen.current) return say(`Couldn't create “${title}”. ${result.why}`);
      end();
      return setSaid(`Couldn't create the screen. ${result.why}`);
    }
    setMade({ id: result.id, title });
    await show(result.id);
    if (!isOpen.current) return say(`Created “${title}”.`);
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
    // It needs nothing else, and what can't be read is said there.
    if (at === VALUES) return <Values />;
    if (!around) return <Waiting />;
    if (at === START && made) return <Made id={made.id} around={around} />;
    if (!displays || !monitors || !stored.doc) return <Waiting />;
    if (at === DISPLAY)
      return (
        <Display
          {...{ chosen, put, awaits, displays, display, isOurs, file, target, sizeOn }}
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
    if (isMaking) return isBusy ? "One moment" : "Create screen";
    if (at === READY) return made ? "Edit screen" : "Go to Screens";
    return "Next";
  };
  const { head: title, lead } = STEPS[at] as (typeof STEPS)[number];
  if (known?.came && !isFirst) return <Came came={known.came} earlier={known.earlier} />;
  return (
    <>
      <Top title="Initial setup">
        <Button kind="bare" disabled={isHeld} onClick={() => go("screens")}>
          Close setup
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

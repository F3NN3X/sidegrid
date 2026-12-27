import { useEffect, useMemo, useRef, useState } from "react";
import type { Display, Displays, WireTouchscreens } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { Dialog } from "../../../ui/dialog.tsx";
import { Note } from "../../../ui/note.tsx";
import type { Doc } from "../../files/document.ts";
import { openSettings } from "../../frame/app.ts";
import { keep, kept as remembered } from "../../frame/kept.ts";
import { Driver, idOf, nameOf } from "../../pick/touch/driver.tsx";
import { Elsewhere, end, give, goes, put } from "../../pick/touch/server.ts";
import * as steps from "../../pick/touch/steps.ts";
import styles from "../../pick/touch/touch.module.css";
import { set } from "../changes.ts";

/** Milliseconds between two questions to the server: a touch is heard of this late. */
const LOOK = 300;
/** So long a touchscreen has, until the next one is read. */
const TURN = 8000;

interface Props {
  own: Display;
  file: Doc<Displays>;
  touchscreens: WireTouchscreens["touchscreens"];
  /** Of those, the ones that no other display has. */
  free: readonly steps.Touchscreen[];
  /** Where it begins. Left out: where it was closed. `anew`: the display is on another monitor since then. `four`: only the four circles. */
  from?: "anew" | "four";
  onGiveBack: (touchscreen: steps.Touchscreen) => void;
  /** The display isn't open, and somebody wants to open it. */
  onOpen: () => void;
  onClose: () => void;
}

/** `far`: the display is only on another device. */
type How = steps.How & { pages?: number; far?: boolean; isGone?: boolean; isElsewhere?: boolean };

/** Has the display show the step, and hears what was touched there. */
function useStep(
  { id, kind }: Display,
  now: steps.Now,
  setNow: (change: (now: steps.Now) => steps.Now) => void,
): { how: How; take: () => void } {
  const [how, setHow] = useState<How>({});
  const isPage = kind !== "window";
  /** How often it was taken over from another page of the studio. */
  const [taken, setTaken] = useState(0);
  const last = useRef({ now, how });
  last.current = { now, how };
  useEffect(() => {
    let timer: ReturnType<typeof setTimeout>;
    let isOver = false;
    let isElsewhere = false;
    let takes = taken > 0;
    let asked: Promise<unknown> = Promise.resolve();
    let [read, since] = ["", 0];
    const look = async () => {
      const { panel, ...show } = steps.shown(last.current.now, last.current.how);
      const step = steps.shown(last.current.now).step;
      if (read !== step) [read, since] = [step, performance.now()];
      try {
        const { touches, pages, far, state, why, off } = await put(id, show, panel, takes);
        takes = false;
        if (isOver) return;
        setHow({ pages, far, state, why, off });
        const isLate = pages > 0 && !off && (state === "wrong" || performance.now() - since > TURN);
        setNow((now) => {
          const is = (one: steps.Now) => steps.shown(one).step;
          const after = touches.reduce(
            (one, touch) => (is(one) === touch.step ? steps.touched(one, touch, isPage) : one),
            now,
          );
          return after === now && isLate ? steps.next(now) : after;
        });
      } catch (why) {
        isElsewhere = why instanceof Elsewhere;
        if (!isOver) setHow(isElsewhere ? { isElsewhere } : { isGone: true });
      }
    };
    const again = () => {
      asked = look().then(() => {
        // It is taken over only when somebody says so.
        if (!isOver && !isElsewhere) timer = setTimeout(again, LOOK);
      });
    };
    again();
    return () => {
      isOver = true;
      clearTimeout(timer);
      // What is still on its way would begin it anew.
      void asked.then(() => (isElsewhere ? undefined : end(id)));
    };
  }, [id, isPage, setNow, taken]);
  const take = () => {
    setHow({});
    setTaken((times) => times + 1);
  };
  return { how, take };
}

const NONE: readonly steps.Touchscreen[] = [];

/** Finds out how a finger on a display gets to Sidegrid, one step at a time. It can be closed at any of them, and goes on there. */
export function SetUp({ own, file, touchscreens, free: others, from, onGiveBack, onOpen, onClose }: Props) {
  const { id, title } = own;
  const name = `touch.${id}`;
  const [now, setNow] = useState(() =>
    from === "anew"
      ? steps.anew(own.panel, others)
      : from === "four" && own.panel
        ? steps.onlyFour(own.panel, others)
        : steps.resume(remembered(name), own.panel, others, touchscreens),
  );
  const { how, take } = useStep(own, now, setNow);
  const [notSaved, setNotSaved] = useState("");
  const isFar = how.far === true;
  const { over } = now;
  // On another device nothing of this PC is its touchscreen.
  const free = useMemo(
    () => (isFar ? NONE : steps.open({ over }, others, touchscreens)),
    [isFar, over, others, touchscreens],
  );
  useEffect(() => setNow((now) => steps.listed(isFar ? steps.elsewhere(now) : now, free)), [free, isFar]);

  const all = file.state().doc?.displays ?? [];
  const read = free.find((one) => one.port === now.ports[now.at]);
  const its = now.panel?.usb ? { port: now.panel.port, usb: now.panel.usb } : read;
  const had = its && steps.hadPlace(all, id, its);
  const costs = had !== undefined;
  const known = steps.kept(now, costs);
  const takes = known !== undefined && known.port === over;
  useEffect(() => {
    if (known) void give(file, id, known, takes).then(setNotSaved);
  }, [known, takes, file, id]);
  const saved = own.panel;
  // Windows has the new one, and the one that was set up isn't there: nothing would ever be read.
  const isOver = now.isWindows === true && saved !== undefined;
  const isUseless = isOver && !touchscreens.some((one) => one.ready && steps.isAt(saved, one));
  useEffect(() => {
    if (isUseless) file.change(set(id, { panel: undefined }));
  }, [isUseless, file, id]);
  useEffect(() => {
    if (!how.isElsewhere) keep(name, steps.remembered(now, saved, costs));
  }, [now, saved, costs, name, how.isElsewhere]);
  const giveBack = (one: steps.Touchscreen, isOther = false) => {
    // Without its driver there is nothing to go on with.
    if (!isOther) keep(name, "");
    onGiveBack(one);
  };

  const { step, ports, at, isWindows } = now;
  const { say, about, at: circle } = steps.shown(now, how);
  const touchscreen = read;
  const mistaken = steps.mistaken(now, free);
  const taken = touchscreens.flatMap((one) => {
    const holder = all.find(({ id: other, panel }) => other !== id && steps.isAt(panel, one));
    return holder ? [{ ...one, by: holder.title }] : [];
  });
  const isTouched = step === "windows" || step === "circles" || step === "points" || step === "try";
  const nth = steps.STEPS.findIndex((one) => one.step === step);
  const count = steps.STEPS.length;
  const isMissing = isTouched && how.state === "missing";
  const isWrong = isTouched && how.state === "wrong";
  const moved = steps.movedIn(now, free);
  const movedOver = moved && steps.hadPlace(all, id, moved);
  const goThere = (port: string) => {
    // What was set up before goes along, also when this is closed now.
    if (saved && saved.port === now.ports[now.at]) void give(file, id, { ...saved, port }, false).then(setNotSaved);
    setNow((now) => steps.moveTo(now, port));
  };
  if (how.isElsewhere)
    return (
      <Dialog
        title={`Touch on “${title}”`}
        help="touch/set-it-up"
        onClose={onClose}
        foot={
          <>
            <Button onClick={onClose}>Close</Button>
            <Button
              kind="main"
              onClick={() => {
                // The other one can have saved something.
                setNow(() => steps.resume(remembered(name), own.panel, others, touchscreens));
                take();
              }}
            >
              Go on here
            </Button>
          </>
        }
      >
        <Note kind="alert">
          The touch of “{title}” is being set up in another window of the studio. Go on there, or do it here: then it
          stops there.
        </Note>
      </Dialog>
    );
  return (
    <Dialog
      title={`Touch on “${title}”`}
      help="touch/set-it-up"
      onClose={onClose}
      foot={
        step === "done" ? (
          <Button kind="main" onClick={onClose}>
            Done
          </Button>
        ) : (
          <>
            {step === "points" && <Button onClick={() => setNow(steps.again)}>From the first circle</Button>}
            {step === "points" && from !== "four" && (
              <Button onClick={() => setNow(steps.withoutFour)}>Without these circles</Button>
            )}
            {step === "try" && <Button onClick={() => setNow(steps.pointsAgain)}>Set the four again</Button>}
            {(isMissing || isWrong || (step === "driver" && !touchscreen)) && (
              <Button onClick={() => setNow(steps.another)}>Another touchscreen</Button>
            )}
            {(step === "which" || step === "driver" || step === "circles") && (
              <Button onClick={() => setNow((now) => steps.back(now, touchscreens))}>Back</Button>
            )}
            <Button onClick={onClose}>Close</Button>
            {step === "windows" && (
              <Button kind="main" onClick={() => setNow((now) => steps.notWindows(now, free))}>
                Nothing happens
              </Button>
            )}
          </>
        )
      }
    >
      {nth >= 0 && (
        <div className={styles.bar} aria-hidden="true">
          {steps.STEPS.map((one, i) => (
            <i key={one.step} data-on={i <= nth ? "" : undefined} />
          ))}
        </div>
      )}
      <div className={styles.say} role="status">
        {nth >= 0 && (
          <span className={styles.lead}>
            Step {nth + 1} of {count}: {steps.STEPS[nth].title}
          </span>
        )}
        <b>{circle ? `${say} on “${title}”` : say}</b>
        {(circle || isMissing) && about && <span className={styles.lead}>{about}</span>}
      </div>
      {how.off && (step === "circles" || step === "points" || step === "try") && (
        <Note kind="alert">
          <span>
            Sidegrid lets every touchscreen go while “Read touchscreens over USB” is off. Turn it on, and this goes on
            by itself.
          </span>
          <Button onClick={() => openSettings("touch")}>Open the settings</Button>
        </Note>
      )}
      {how.isGone && <Note kind="alert">The server doesn't answer. This goes on when it is there again.</Note>}
      {isWrong && (
        <Note kind="alert">
          Close any other program that reads the touchscreen, such as one of its maker. Then unplug its USB cable, and
          plug it in again. This goes on by itself once it can be read. If it is another device, press “Another
          touchscreen”.
        </Note>
      )}
      {moved && (
        <Note kind="alert">
          <span>
            “{nameOf(moved)}” (USB ID {idOf(moved)}) is plugged in somewhere else now. Is it the one of this display?
            {movedOver && ` ${goes(movedOver.title)}`}
          </span>
          <Button onClick={() => goThere(moved.port)}>It is this one</Button>
        </Note>
      )}
      {had && !moved && step !== "done" && step !== "windows" && step !== "which" && (
        <Note>{goes(had.title)} Until the last step here is done, it stays.</Note>
      )}
      {mistaken && (
        <Note kind="alert">
          <span>
            “{nameOf(mistaken)}” (USB ID {idOf(mistaken)}) got the driver WinUSB, and that is another device. It doesn't
            work in Windows now, or only in part.
          </span>
          <Button onClick={() => giveBack(mistaken, true)}>Give it back to Windows</Button>
        </Note>
      )}
      {isTouched && how.pages === 0 && (
        <Note kind="alert">
          <span>“{title}” isn't open now, so nothing can be touched there. Open it, and this goes on by itself.</span>
          <Button onClick={onOpen}>{own.kind === "window" ? "Another monitor" : "In Rust Panel"}</Button>
        </Note>
      )}
      {isTouched && (how.pages ?? 0) > 1 && (
        <Note>
          “{title}” is open {how.pages} times. A touchscreen that Sidegrid reads works only on the page that was opened
          last.
        </Note>
      )}
      {step === "windows" && own.kind !== "window" && (
        <Note>
          <span>
            In Rust Panel, <b>Interactive</b> has to be on for the panel that shows this display. Without it no touch
            gets to the page. Turn it on there, and touch the circle again.
          </span>
        </Note>
      )}
      {step === "which" && isFar && (
        <Note>
          “{title}” is on another device. Touch over USB works only on the PC that runs Sidegrid. Look in the settings
          of that device why it doesn't hear the finger.
        </Note>
      )}
      {step === "which" && !isFar && (
        <Which
          free={free}
          taken={taken}
          gone={steps.gone(now, touchscreens)}
          onChoose={(port) => setNow((now) => steps.choose(now, port, free))}
          onTake={(port) => setNow((now) => steps.takeOver(now, port, touchscreens))}
        />
      )}
      {step === "driver" && touchscreen?.part && (
        <Note kind="alert">
          <span>
            In Zadig a single part of “{nameOf(touchscreen)}” was chosen, and Sidegrid can only read all of it. Do it
            once more as it says here, and choose the one with <b>(Composite Parent)</b> behind its name. Or give it
            back, if Windows is to have it.
          </span>
          <Button onClick={() => giveBack(touchscreen)}>Give it back to Windows</Button>
        </Note>
      )}
      {step === "driver" &&
        (touchscreen ? (
          <Driver touchscreen={touchscreen} />
        ) : (
          <Note kind="alert">
            The touchscreen isn't plugged in now. That is so for a moment while its driver is changed. Otherwise plug
            its USB cable in again.
          </Note>
        ))}
      {step === "circles" && circle && (
        <p className={styles.lead}>
          {ports.length > 1
            ? `There are ${ports.length} touchscreens. Each is read for some seconds, now number ${at + 1}. Touch the circle every few seconds until it moves on.`
            : "From the two circles Sidegrid finds out whether the touchscreen is turned or mirrored."}
        </p>
      )}
      {step === "circles" && touchscreen?.ready && now.before === undefined && (
        <Note>
          <span>
            “{nameOf(touchscreen)}” (USB ID {idOf(touchscreen)}) has the driver for Sidegrid. Windows hears no touch on
            it.
          </span>
          <Button onClick={() => giveBack(touchscreen)}>Give it back to Windows</Button>
        </Note>
      )}
      {step === "done" && (
        <p>
          {isWindows
            ? "Windows, or the device this display is on, handles its touches. There is nothing to set up."
            : "Sidegrid reads the touchscreen itself. A touch moves no mouse pointer, and takes the focus from no game."}
          {now.off !== undefined && ` The four touches fit each other to ${Math.max(1, Math.round(now.off))} px.`}
        </p>
      )}
      {notSaved && <Note kind="alert">{notSaved}</Note>}
      {step !== "done" && free.length > 0 && (
        <p className={styles.lead}>You can close this at any time. It goes on where you were.</p>
      )}
    </Dialog>
  );
}

interface WhichProps {
  free: readonly steps.Touchscreen[];
  /** Those of other displays, with whose they are. */
  taken: readonly (steps.Touchscreen & { by: string })[];
  /** Those that were in the list before. */
  gone: readonly steps.Touchscreen[];
  onChoose: (port: string) => void;
  onTake: (port: string) => void;
}

function Which({ free, taken, gone, onChoose, onTake }: WhichProps) {
  const [port, setPort] = useState<string>();
  const unplugged = gone.length > 0 && (
    <Note kind="status">
      Not plugged in now: {gone.map((one) => `“${nameOf(one)}” (USB ID ${idOf(one)})`).join(", ")}. If that is the
      touchscreen of this display, plug it in again, and choose it when it is back in the list.
    </Note>
  );
  const others = taken.map(({ port, by, ...one }) => (
    <div key={port}>
      <b>{nameOf(one)}</b>
      <small>
        USB ID {idOf(one)}. “{by}” has it
      </small>
      <Button aria-label={`Take it over from ${by}`} onClick={() => onTake(port)}>
        Take it over
      </Button>
    </div>
  ));
  const loses = taken.length > 0 && (
    <p className={styles.lead}>A display that has one keeps it until the last step here is done.</p>
  );
  if (free.length === 0 && taken.length > 0)
    return (
      <>
        <p>
          {taken.length === 1
            ? `The one there is belongs to “${taken[0].by}”.`
            : "Those there are belong to other displays."}{" "}
          If this display has another one, plug in its USB cable, and it is found by itself.
        </p>
        {unplugged}
        <fieldset className={styles.list} aria-label="Touchscreens">
          {others}
        </fieldset>
        {loses}
      </>
    );
  if (free.length === 0 && unplugged) return unplugged;
  if (free.length === 0)
    return (
      <Note>
        Windows knows of no touchscreen on USB that is free. The panel needs a USB cable to this PC beside the one for
        its picture. Plug it in, and it is found by itself. Built-in touchscreens of laptops, pens and touchpads can't
        be read.
      </Note>
    );
  return (
    <>
      <p className={styles.lead}>
        Unplug the USB cable of the panel for a moment: the one that goes from this list is it.
      </p>
      {unplugged}
      <fieldset className={styles.list} aria-label="Touchscreens">
        {free.map((one) => (
          <label key={one.port} data-on={port === one.port ? "" : undefined}>
            <input type="radio" name="touchscreen" checked={port === one.port} onChange={() => setPort(one.port)} />
            <b>{nameOf(one)}</b>
            <small>
              USB ID {idOf(one)},{" "}
              {one.ready ? "Sidegrid can read it" : one.part ? "a part of it has WinUSB" : "Windows has it"}
            </small>
          </label>
        ))}
        {others}
      </fieldset>
      {loses}
      <div>
        <Button kind="main" disabled={!free.some((one) => one.port === port)} onClick={() => port && onChoose(port)}>
          It is this one
        </Button>
      </div>
    </>
  );
}

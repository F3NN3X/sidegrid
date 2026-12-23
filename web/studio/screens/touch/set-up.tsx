import { useEffect, useRef, useState } from "react";
import type { Display, Displays, WireTouchscreens } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { Dialog } from "../../../ui/dialog.tsx";
import { Note } from "../../../ui/note.tsx";
import type { Doc } from "../../files/document.ts";
import { keep, kept as remembered } from "../../frame/kept.ts";
import { save } from "../../pick/display/window.ts";
import { Driver, idOf, nameOf } from "./driver.tsx";
import { Elsewhere, end, put } from "./server.ts";
import * as steps from "./steps.ts";
import styles from "./touch.module.css";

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
  onGiveBack: (touchscreen: steps.Touchscreen) => void;
  onClose: () => void;
}

/** Has the display show the step, and hears what was touched there. */
function useStep(id: string, now: steps.Now, setNow: (change: (now: steps.Now) => steps.Now) => void) {
  const [how, setHow] = useState<steps.How & { pages?: number; isGone?: boolean; isElsewhere?: boolean }>({});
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
        const { touches, pages, state, why } = await put(id, show, panel, takes);
        takes = false;
        if (isOver) return;
        setHow({ pages, state, why });
        const isLate = pages > 0 && (state === "wrong" || performance.now() - since > TURN);
        setNow((now) => {
          const is = (one: steps.Now) => steps.shown(one).step;
          const after = touches.reduce((one, touch) => (is(one) === touch.step ? steps.touched(one, touch) : one), now);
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
  }, [id, setNow, taken]);
  const take = () => {
    setHow({});
    setTaken((times) => times + 1);
  };
  return { how, take };
}

/** Finds out how a finger on a display gets to Sidegrid, one step at a time. It can be closed at any of them, and goes on there. */
export function SetUp({ own, file, touchscreens, free, onGiveBack, onClose }: Props) {
  const { id, title } = own;
  const name = `touch.${id}`;
  const [now, setNow] = useState(() => steps.resume(remembered(name), own.panel, free, touchscreens));
  const { how, take } = useStep(id, now, setNow);
  const [notSaved, setNotSaved] = useState("");
  useEffect(() => setNow((now) => steps.listed(now, free)), [free]);

  const known = steps.kept(now);
  useEffect(() => {
    if (!known) return;
    void save(file, id, { panel: known }).then((done) => setNotSaved("why" in done ? done.why : ""));
  }, [known, file, id]);
  const saved = own.panel;
  useEffect(() => {
    if (!how.isElsewhere) keep(name, steps.remembered(now, saved));
  }, [now, saved, name, how.isElsewhere]);
  const giveBack = (one: steps.Touchscreen, isOther = false) => {
    // Without its driver there is nothing to go on with.
    if (!isOther) keep(name, "");
    onGiveBack(one);
  };

  const { step, ports, at, isWindows } = now;
  const { say, about, at: circle } = steps.shown(now, how);
  const touchscreen = free.find((one) => one.port === ports[at]);
  const mistaken = steps.mistaken(now, free);
  const isTouched = step === "windows" || step === "circles" || step === "points" || step === "try";
  const nth = steps.STEPS.findIndex((one) => one.step === step);
  const count = steps.STEPS.length;
  const isMissing = isTouched && how.state === "missing";
  const isWrong = isTouched && how.state === "wrong";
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
                setNow(() => steps.resume(remembered(name), own.panel, free, touchscreens));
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
            {step === "try" && <Button onClick={() => setNow(steps.pointsAgain)}>Set the four again</Button>}
            {(isMissing || isWrong || (step === "driver" && !touchscreen)) && (
              <Button onClick={() => setNow(steps.another)}>Another touchscreen</Button>
            )}
            {(step === "which" || step === "driver" || step === "circles") && (
              <Button onClick={() => setNow(steps.back)}>Back</Button>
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
      {how.isGone && <Note kind="alert">The server doesn't answer. This goes on when it is there again.</Note>}
      {isWrong && (
        <Note kind="alert">
          Close any other program that reads the touchscreen, such as one of its maker. Then unplug its USB cable, and
          plug it in again. This goes on by itself once it can be read. If it is another device, press “Another
          touchscreen”.
        </Note>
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
          “{title}” isn't open now, so nothing can be touched there. Open it, and this goes on by itself.
        </Note>
      )}
      {isTouched && (how.pages ?? 0) > 1 && (
        <Note>
          “{title}” is open {how.pages} times. A touchscreen that Sidegrid reads works only on the page that was opened
          last.
        </Note>
      )}
      {step === "windows" && (
        <Note>
          <span>
            In InfoPanel or Rust Panel, <b>Interactive</b> has to be on for the profile that shows this display. Without
            it no touch gets to the page. Turn it on there, and touch the circle again.
          </span>
        </Note>
      )}
      {step === "which" && (
        <Which
          free={free}
          gone={steps.gone(now, free)}
          onChoose={(port) => setNow((now) => steps.choose(now, port, free))}
        />
      )}
      {step === "driver" && touchscreen?.part && (
        <Note kind="alert">
          <span>
            Only a part of “{nameOf(touchscreen)}” has the driver WinUSB. Sidegrid can only read a touchscreen that has
            it as a whole. Give it back to Windows first, and then do it as it says here.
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
  /** Those that were in the list before. */
  gone: readonly steps.Touchscreen[];
  onChoose: (port: string) => void;
}

function Which({ free, gone, onChoose }: WhichProps) {
  const [port, setPort] = useState<string>();
  const unplugged = gone.length > 0 && (
    <Note kind="status">
      Not plugged in now: {gone.map((one) => `“${nameOf(one)}” (USB ID ${idOf(one)})`).join(", ")}. If that is the
      touchscreen of this display, plug it in again, and choose it when it is back in the list.
    </Note>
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
      </fieldset>
      <div>
        <Button kind="main" disabled={!free.some((one) => one.port === port)} onClick={() => port && onChoose(port)}>
          It is this one
        </Button>
      </div>
    </>
  );
}

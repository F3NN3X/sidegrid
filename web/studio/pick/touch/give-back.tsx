import { useEffect, useState } from "react";
import type { Displays } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { Dialog } from "../../../ui/dialog.tsx";
import { Note } from "../../../ui/note.tsx";
import type { Doc } from "../../files/document.ts";
import { giveBackTouchscreen, inApp } from "../../frame/app.ts";
import { idOf, nameOf } from "./driver.tsx";
import { Elsewhere, end, put, takeOff } from "./server.ts";
import type { Touchscreen } from "./steps.ts";
import styles from "./touch.module.css";

const AGAIN = 2000;
/** What the display shows while Windows asks. Nothing is read then, so the touchscreen is free. */
const SHOWS = {
  step: "back",
  say: "Windows gets the touchscreen back",
  about: "Answer the question of Windows on this PC.",
};

type Went = "asks" | "busy" | "goes-on" | "done" | "restart" | "left" | "none" | "no";

interface Props {
  /** The display that it is on. Left out: none has it, so nothing reads it. */
  display?: string;
  touchscreen: Touchscreen;
  file: Doc<Displays>;
  onClose: () => void;
}

/** Takes WinUSB off a touchscreen again, so Windows handles it as before. */
export function GiveBack({ display, touchscreen, file, onClose }: Props) {
  const [went, setWent] = useState<Went>("asks");
  const [said, setSaid] = useState("");
  const isBusy = went === "busy";
  const isHeld = isBusy || went === "goes-on";
  useEffect(() => {
    if (!isHeld || display === undefined) return;
    const timer = setInterval(() => void put(display, SHOWS).catch(() => {}), AGAIN);
    return () => {
      clearInterval(timer);
      void end(display);
    };
  }, [isHeld, display]);

  const [name, id] = [`“${nameOf(touchscreen)}”`, <code key="id">{idOf(touchscreen)}</code>];
  const give = async () => {
    setWent("busy");
    setSaid("");
    try {
      // The touchscreen is free when the answer is there. Without that Windows couldn't change its driver now.
      if (display !== undefined) await put(display, SHOWS);
      const how = await giveBackTouchscreen(touchscreen.usb);
      // After a restart Windows can still turn out to have done something else.
      const isBack = how === "done" || how === "left";
      if (isBack && display !== undefined && !(await takeOff(file, touchscreen)))
        setSaid(
          "The display still has it in its settings: they can't be saved now. What is in the way is said under Screens.",
        );
      setWent(how);
    } catch (why) {
      const isElsewhere = why instanceof Elsewhere;
      if (isElsewhere) setSaid(`${why.message} Close it there first. Nothing was changed.`);
      else setSaid(typeof why === "string" ? why : "The server doesn't answer. Nothing was changed.");
      setWent("asks");
    }
  };
  const isOver = went === "done" || went === "restart" || went === "left" || went === "none" || went === "goes-on";
  return (
    <Dialog
      title="Give it back to Windows"
      help="touch/give-it-back-to-windows"
      onClose={() => isBusy || onClose()}
      foot={
        isOver ? (
          <Button kind="main" onClick={onClose}>
            Done
          </Button>
        ) : (
          <>
            <Button onClick={onClose} disabled={isBusy}>
              Cancel
            </Button>
            {inApp && (
              <Button kind="main" onClick={() => void give()} disabled={isBusy}>
                {went === "no" ? "Ask again" : "Give it back"}
              </Button>
            )}
          </>
        )
      }
    >
      <div className={styles.note}>
        {!isOver && !isBusy && (
          <>
            <p>
              Sidegrid takes the driver WinUSB off {name} (USB ID {id}), and Windows gives it its own driver again. The
              certificate that Zadig made for that goes too. Nothing else on this PC is changed.
            </p>
            <p className={styles.lead}>
              Windows asks first whether “Windows PowerShell” may make changes. That is this: answer Yes. After that a
              touch moves the mouse pointer again, and takes the focus from a game.
            </p>
          </>
        )}
        {isBusy && (
          <p role="status">
            Windows asks whether “Windows PowerShell” may make changes. Answer Yes. Then it takes up to a minute.
          </p>
        )}
        {went === "done" && <p role="status">Windows has {name} again.</p>}
        {went === "goes-on" && (
          <p role="status">
            Windows is still at it, after three minutes. It goes on by itself, also when you close this, and can't be
            started a second time meanwhile. How it went, you see{" "}
            {display === undefined ? "in the list" : "at the display"} under Touch.
          </p>
        )}
        {went === "restart" && (
          <p role="status">
            Windows has {name} again after the next restart of this PC.
            {display !== undefined && " After that, take it off the display here."}
          </p>
        )}
        {went === "left" && (
          <p role="status">
            Windows has {name} again. Only the certificate that Zadig made for its driver couldn't be taken out of
            Windows.
          </p>
        )}
        {went === "none" && <p role="status">{name} has no WinUSB any more, so there was nothing to change.</p>}
      </div>
      {went === "no" && (
        <Note kind="alert">
          You answered No, or the question went away by itself, so nothing was changed. Sidegrid goes on reading it. To
          give it back after all, press “Ask again” and answer Yes.
        </Note>
      )}
      {(went === "done" || went === "left") && (
        <Note>
          If a touch does nothing now, unplug its USB cable and plug it in again. If it lands on another monitor, search
          in Windows for “Calibrate the screen for pen or touch input”, open it, and press Setup.
        </Note>
      )}
      {!inApp && <Note>This works only in the Sidegrid app, and not in a browser.</Note>}
      {said && <Note kind="alert">{said}</Note>}
    </Dialog>
  );
}

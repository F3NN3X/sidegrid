import { useEffect, useState } from "react";
import type { Display, Screen } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { Dialog } from "../../../ui/dialog.tsx";
import type { Monitor } from "../../pick/display/window.ts";
import { ResizeScreen } from "../../pick/screen/resize.tsx";
import styles from "./window.module.css";

/** A display went to another monitor. */
export interface Moved {
  /** As it was before that. */
  before: Display;
  monitor: Monitor;
  /** What was set up for touch there came along. */
  hasTouch?: boolean;
}

/** Whether it went from one monitor to another: only then can something not fit any more. */
export const isOther = ({ before, monitor }: Moved) =>
  before.kind === "window" && before.path?.toLowerCase() !== monitor.path.toLowerCase();

interface Props {
  moved: Moved;
  /** As it is now. */
  own: Display;
  /** What it shows, when that is one of the user's. */
  screen?: { id: string; doc: Screen };
  widgets: Readonly<Record<string, unknown>>;
  shownOn: readonly string[];
  onTouch: () => void;
  onClose: () => void;
}

/** What was made for the monitor before, one after the other. */
export function Fits({ moved, own, screen, widgets, shownOn, onTouch, onClose }: Props) {
  const { before, monitor, hasTouch } = moved;
  const [isPast, setPast] = useState(false);
  const [resizes, setResizes] = useState(false);
  const size = screen?.doc.size;
  // One of the same shape fills it as well.
  const isOff = size && size.width * monitor.height !== size.height * monitor.width;
  const step = isOff && !isPast ? "size" : own.panel && !hasTouch ? "touch" : undefined;
  useEffect(() => {
    if (!step) onClose();
  }, [step, onClose]);
  if (!step) return null;
  if (step === "size" && resizes && screen)
    return (
      <ResizeScreen
        id={screen.id}
        widgets={widgets}
        shownOn={shownOn}
        first={{ width: monitor.width, height: monitor.height }}
        onClose={() => setResizes(false)}
        onDone={() => setPast(true)}
      />
    );
  const goOn = step === "size" ? () => setPast(true) : onClose;
  return (
    <Dialog
      title={`“${own.title}” is on another monitor`}
      help="displays/another-monitor-in-its-place"
      onClose={onClose}
      foot={
        <>
          <Button onClick={goOn}>Not now</Button>
          {step === "size" ? (
            <Button kind="main" onClick={() => setResizes(true)}>
              Change its size…
            </Button>
          ) : (
            <Button kind="main" onClick={onTouch}>
              Set up touch
            </Button>
          )}
        </>
      }
    >
      <p className={styles.lead}>
        {step === "size"
          ? `“${screen?.doc.title}” is made for ${size?.width} × ${size?.height}. This monitor has ${monitor.width} × ${monitor.height}.`
          : before.monitor === own.monitor
            ? "If this is another panel than before, touch has to be set up again."
            : "Touch was set up for another panel."}
      </p>
    </Dialog>
  );
}

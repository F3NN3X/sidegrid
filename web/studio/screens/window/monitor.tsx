import { useId, useState } from "react";
import type { Display, Displays } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { Dialog } from "../../../ui/dialog.tsx";
import { Field, Text } from "../../../ui/field.tsx";
import { Note } from "../../../ui/note.tsx";
import type { Doc } from "../../files/document.ts";
import { call, inApp } from "../../frame/app.ts";
import { Waiting } from "../../frame/waiting.tsx";
import { monitorOf, nameOf, ON_MAIN, save, useMonitorsNow, whyNone, windowOn } from "../../pick/display/window.ts";
import { Sizes } from "../../pick/screen/sizes.tsx";
import type { Moved } from "./fits.tsx";
import styles from "./window.module.css";

interface Props {
  file: Doc<Displays>;
  /** The display that goes there. Left out: a new one. */
  own?: Display;
  onClose: () => void;
  onDone: (id: string, moved?: Moved) => void;
}

/** Which monitor of this PC a display is on. The app opens its window there. */
export function OnMonitor({ file, own, onClose, onDone }: Props) {
  const monitors = useMonitorsNow();
  const [chosen, setChosen] = useState<string>();
  const [said, setSaid] = useState("");
  const [isBusy, setBusy] = useState(false);
  const form = useId();
  const others = (file.state().doc?.displays ?? []).filter((one) => one.kind === "window" && one.id !== own?.id);
  const idOf = (i: number) => monitors?.[i]?.path || `${i}`;
  const at = monitors?.findIndex((_, i) => idOf(i) === chosen) ?? -1;
  const monitor = monitors?.[at];
  const there = monitors && monitor ? others.filter((one) => monitorOf(one, monitors) === monitor) : [];
  const [other] = there;
  /** A new display takes no monitor from another one: whoever wants that has one display too many. */
  const isTaken = other !== undefined && !own;
  /** The touchscreen belongs to the monitor. */
  const panel = there.find((one) => one.panel)?.panel;
  const none = monitor && whyNone(monitor);

  const open = async (title: string) => {
    if (!monitor || isTaken || none) return;
    setBusy(true);
    const name = own ? {} : { title: title.trim() || monitor.title || "Monitor" };
    const touch = own && panel ? { panel } : {};
    const leaves = there.map((one) => one.id);
    const done = await save(file, own?.id, { ...windowOn(monitor), ...name, ...touch }, leaves);
    if ("id" in done) return onDone(done.id, own && { before: own, monitor, hasTouch: panel !== undefined });
    setSaid(done.why);
    setBusy(false);
  };
  return (
    <Dialog
      title="On a monitor of this PC"
      help="displays/on-a-monitor-of-this-pc"
      onClose={onClose}
      foot={
        <>
          {inApp && <Button onClick={() => call("number_monitors")}>Show the numbers</Button>}
          <Button onClick={onClose}>Cancel</Button>
          <Button kind="main" type="submit" form={form} disabled={isBusy || !monitor || isTaken || !!none}>
            Open it there
          </Button>
        </>
      }
    >
      <p className={styles.lead}>
        Sidegrid opens a window that fills the monitor. It is there again after a restart, and when the monitor was off.
      </p>
      <form
        id={form}
        className={styles.form}
        onSubmit={(event) => {
          event.preventDefault();
          void open(String(new FormData(event.currentTarget).get("title") ?? ""));
        }}
      >
        {!monitors && <Waiting />}
        {monitors?.length === 0 && <Note>Windows knows of no monitor that is on.</Note>}
        {monitors && monitors.length > 0 && (
          <Sizes
            legend="Which monitor"
            sizes={monitors.map((one, i) => ({ ...one, id: idOf(i), title: nameOf(one, i) }))}
            value={chosen}
            onValue={setChosen}
          />
        )}
        {!own && (
          <Field label="Name">
            <Text name="title" maxLength={60} placeholder={monitor?.title || "Side monitor"} />
          </Field>
        )}
      </form>
      {isTaken && <Note>“{other.title}” is on this monitor already.</Note>}
      {own && other && !none && (
        <Note>
          “{other.title}” is on this monitor now. It leaves it to “{own.title}”
          {panel && ", with the touch that was set up there"}, and keeps its other settings.
        </Note>
      )}
      {none && !isTaken && <Note>{none}</Note>}
      {monitor?.main && !isTaken && !none && <Note>{ON_MAIN}</Note>}
      {own && monitor && !none && <Note>Wherever “{own.title}” is shown now, that ends.</Note>}
      {said && <Note kind="alert">{said}</Note>}
    </Dialog>
  );
}

import { useId, useState } from "react";
import type { Display, Displays } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { Dialog } from "../../../ui/dialog.tsx";
import { Field, Text } from "../../../ui/field.tsx";
import { Note } from "../../../ui/note.tsx";
import type { Doc } from "../../files/document.ts";
import { call, inApp } from "../../frame/app.ts";
import { Waiting } from "../../frame/waiting.tsx";
import { Sizes } from "../../pick/screen/sizes.tsx";
import { monitorOf, nameOf, save, useMonitorsNow, whyNone, windowOn } from "./server.ts";
import styles from "./window.module.css";

interface Props {
  file: Doc<Displays>;
  /** The display that goes there. Left out: a new one. */
  own?: Display;
  onClose: () => void;
  onDone: (id: string) => void;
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
  const other = monitors && monitor && others.find((one) => monitorOf(one, monitors) === monitor);
  const none = monitor && whyNone(monitor);

  const open = async (title: string) => {
    if (!monitor || other || none) return;
    setBusy(true);
    const name = own ? {} : { title: title.trim() || monitor.title || "Monitor" };
    const done = await save(file, own?.id, { ...windowOn(monitor), ...name });
    if ("id" in done) return onDone(done.id);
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
          <Button kind="main" type="submit" form={form} disabled={isBusy || !monitor || !!other || !!none}>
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
      {other && <Note>“{other.title}” is on this monitor already.</Note>}
      {none && !other && <Note>{none}</Note>}
      {monitor?.main && !other && !none && (
        <Note>This is your main monitor. The window lies under the programs you open there, and over the desktop.</Note>
      )}
      {own && monitor && !other && !none && <Note>Wherever “{own.title}” is shown now, that ends.</Note>}
      {said && <Note kind="alert">{said}</Note>}
    </Dialog>
  );
}

import { useId, useRef, useState } from "react";
import type { Display, Displays } from "../../../formats/types.ts";
import { Button, Buttons } from "../../../ui/button.tsx";
import { Dialog } from "../../../ui/dialog.tsx";
import { Field, Text } from "../../../ui/field.tsx";
import { Note } from "../../../ui/note.tsx";
import type { Doc } from "../../files/document.ts";
import { call, inApp } from "../../frame/app.ts";
import { Waiting } from "../../frame/waiting.tsx";
import { monitorOf, nameOf, ON_MAIN, save, useMonitorsNow, whyNone, windowOn } from "../../pick/display/window.ts";
import { Sizes } from "../../pick/screen/sizes.tsx";
import type { Moved } from "./fits.tsx";
import { type Panel, showHere, useFocusBack, usePanels } from "./shown-by.ts";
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
  const { panels, isSilent } = usePanels();
  const [chosen, setChosen] = useState<string>();
  const [said, setSaid] = useState("");
  /** What was pressed and isn't done yet. The question stays as it was meanwhile. */
  const [doing, setDoing] = useState<{ takes: boolean; theirs?: Panel }>();
  const isBusy = doing !== undefined;
  const opens = useRef<HTMLButtonElement>(null);
  const takes = useRef<HTMLButtonElement>(null);
  /** Which of the two did nothing the last time. */
  const [failed, setFailed] = useState<"opens" | "takes">();
  const form = useId();
  const others = (file.state().doc?.displays ?? []).filter((one) => one.kind === "window" && one.id !== own?.id);
  const idOf = (i: number) => monitors?.[i]?.path || `${i}`;
  const at = monitors?.findIndex((_, i) => idOf(i) === chosen) ?? -1;
  const monitor = monitors?.[at];
  const there = monitors && monitor ? others.filter((one) => monitorOf(one, monitors) === monitor) : [];
  const [other] = there;
  /** A new display takes no monitor from another one: whoever wants that has one display too many. */
  const isTaken = other !== undefined && !own && !isBusy;
  /** The touchscreen belongs to the monitor. */
  const panel = there.find((one) => one.panel)?.panel;
  const none = monitor && whyNone(monitor);

  const isOn = ({ path }: Panel) => path !== "" && path.toLowerCase() === monitor?.path?.toLowerCase();
  /** Another display that Rust Panel shows there. */
  const theirs = doing ? doing.theirs : panels?.find((one) => one.display !== own?.id && isOn(one));
  /** Nobody knows whether there is one. For a page the server says so itself, and does nothing. */
  const isUnknown = isSilent && !panels && monitor !== undefined && own?.kind !== "page";
  const canTake = theirs?.fills === true && !own && !isTaken && !none;
  useFocusBack(opens, failed === "opens" && !isBusy && !isTaken);
  useFocusBack(takes, failed === "takes" && !isBusy && canTake);
  const titled = file.state().doc?.displays.find((one) => one.id === theirs?.display)?.title ?? theirs?.name;

  const open = async (title: string) => {
    if (!monitor || isTaken || none || isBusy) return;
    setFailed(undefined);
    setDoing({ takes: false, theirs });
    const name = own ? {} : { title: title.trim() || monitor.title || "Monitor" };
    const touch = own && panel ? { panel } : {};
    const leaves = there.map((one) => one.id);
    // A page can be open in Rust Panel, which has to close it first: the server sees to that.
    const put = async (id: string): Promise<{ id: string } | { why: string }> => {
      const { title, path } = monitor;
      const why = await showHere({ display: id, on: { monitor: title || "Monitor", path, leaves } });
      return why ? { why } : { id };
    };
    const done =
      own && own.kind !== "window"
        ? await put(own.id)
        : await save(file, own?.id, { ...windowOn(monitor), ...name, ...touch }, leaves);
    if ("id" in done) return onDone(done.id, own && { before: own, monitor, hasTouch: panel !== undefined });
    setSaid(done.why);
    setFailed("opens");
    setDoing(undefined);
  };
  const take = async (theirs: Panel) => {
    setFailed(undefined);
    setDoing({ takes: true, theirs });
    const { panel, display } = theirs;
    const why = await showHere({ panel, display });
    if (!why) return onDone(display);
    setSaid(why);
    setFailed("takes");
    setDoing(undefined);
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
          <Button ref={opens} kind="main" type="submit" form={form} disabled={isBusy || !monitor || isTaken || !!none}>
            {doing?.takes === false
              ? "One moment…"
              : (theirs || isUnknown) && !isTaken
                ? "Open it there anyway"
                : "Open it there"}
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
      {own && other && !none && !isBusy && (
        <Note>
          “{other.title}” is on this monitor now. It leaves it to “{own.title}”
          {panel && ", with the touch that was set up there"}, and keeps its other settings.
        </Note>
      )}
      {isUnknown && !isTaken && !none && (
        <Note kind="status">
          Rust Panel doesn't answer, so it isn't known whether it shows something on this monitor. A window here and its
          panel would lie over each other. If this stays, close Rust Panel and start it again.
        </Note>
      )}
      {theirs && !isTaken && !none && (
        <Note kind="status">
          <p>
            Rust Panel shows “{titled}” on this monitor already. A window here and its panel would lie over each other.
          </p>
          {canTake && (
            <Buttons>
              <Button ref={takes} disabled={isBusy} onClick={() => void take(theirs)}>
                {doing?.takes ? "One moment…" : `Show “${titled}” with Sidegrid`}
              </Button>
            </Buttons>
          )}
        </Note>
      )}
      {none && !isTaken && <Note>{none}</Note>}
      {monitor?.main && !isTaken && !none && <Note>{ON_MAIN}</Note>}
      {own && monitor && !none && <Note>Wherever “{own.title}” is shown now, that ends.</Note>}
      {said && <Note kind="alert">{said}</Note>}
    </Dialog>
  );
}

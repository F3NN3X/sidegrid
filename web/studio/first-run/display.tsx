import { useState } from "react";
import type { Displays, Display as Kept, WireDisplay } from "../../formats/types.ts";
import { Button } from "../../ui/button.tsx";
import { Choice } from "../../ui/choice.tsx";
import { Field } from "../../ui/field.tsx";
import { Note } from "../../ui/note.tsx";
import { Row, Rows } from "../../ui/rows.tsx";
import { Segments } from "../../ui/segments.tsx";
import type { Doc } from "../files/document.ts";
import { MINE } from "../files/whole.ts";
import { inApp, openSettings } from "../frame/app.ts";
import { look } from "../frame/displays.ts";
import { LetIn } from "../pick/display/let-in.tsx";
import { holderOf, type Monitor, monitorOf, ON_MAIN, save, whyNone, windowOn } from "../pick/display/window.ts";
import { type Sized, Sizes } from "../pick/screen/sizes.tsx";
import { type Chosen, sizeOf, sizesFor, THIS_PC, type Where } from "./chosen.ts";
import styles from "./first-run.module.css";
import { openHere } from "./open-here.ts";

const WHERE = [
  { value: "here", title: THIS_PC, icon: "monitor" },
  { value: "other", title: "Another device", icon: "network" },
  { value: "later", title: "Not now", icon: "clock" },
] as const satisfies { value: Where; title: string; icon: string }[];

interface Props {
  chosen: Chosen;
  put: (more: Partial<Chosen>) => void;
  /** To be asked before one is opened: takes its id once it is there, or once it is known that it is still to come. */
  awaits: () => (id: string, isThere?: boolean) => void;
  monitors: (Monitor & Sized)[];
  /** In the app, the chosen monitor when Sidegrid can open a window on it. */
  target: (Monitor & Sized) | undefined;
  /** Somebody's own display that has its window there. It is left alone until they say otherwise. */
  holder: Kept | undefined;
  file: Doc<Displays>;
  displays: readonly WireDisplay[];
  /** The one that shows the screen. */
  display: WireDisplay | undefined;
  /** Its page can be opened from here: it was before, or it was left behind when the first start was cut off. */
  isOurs: boolean;
  /** How large a display is, when that is known. */
  sizeOn: (id: string) => Sized | undefined;
  /** Other devices may connect. */
  others: boolean;
  /** The id of the screen, once it is made. */
  made: string | undefined;
}

export function Display(props: Props) {
  const { chosen, put, awaits, monitors, target, holder, file, displays, display, isOurs, sizeOn, others, made } =
    props;
  const [isLetting, setLetting] = useState(false);
  const [isBusy, setBusy] = useState(false);
  const [said, setSaid] = useState<string>();
  const { where, own, ours, on } = chosen;
  const size = sizeOf(chosen, monitors);
  const isMonitor = where === "here" && monitors.length > 0;
  const isOn = display !== undefined && display.connections > 0;
  const all = file.state().doc?.displays ?? [];
  const kept = all.find(({ id }) => id === display?.id);
  const isWindow = kept?.kind === "window";
  const monitor = where === "here" ? monitors.find(({ id }) => id === size.id) : undefined;
  const none = inApp && monitor ? whyNone(monitor) : undefined;
  /** Its window is to come to the chosen monitor: a new one, or one made here that is elsewhere. */
  const isToCome =
    target !== undefined && (!display || (isOurs && !!kept && !holderOf(target, all, monitors) && (isWindow || !isOn)));

  const come = (id: string) => {
    put({ display: id });
    void look();
  };
  const open = async () => {
    setBusy(true);
    setSaid(undefined);
    const again = display && isOurs ? { display: display.id } : {};
    const screen = made && { screen: MINE + made };
    const comes = awaits();
    setSaid(
      await openHere({ title: isMonitor ? size.title : THIS_PC, ...again, ...screen }, (id) => {
        comes(id);
        void look();
      }),
    );
    setBusy(false);
  };
  const openThere = async () => {
    if (!target) return;
    setBusy(true);
    setSaid(undefined);
    // One that couldn't be saved is still to come: it isn't made again.
    const waiting = all.find((one) => one.kind === "window" && ours.includes(one.id))?.id;
    const id = display && isOurs ? display.id : waiting;
    const screen = made && { screen: MINE + made };
    const comes = awaits();
    const done = await save(file, id, { ...windowOn(target), title: target.title, ...screen });
    if ("id" in done) {
      comes(done.id);
      void look();
    } else {
      comes(done.waits, false);
      setSaid(done.why);
    }
    setBusy(false);
  };
  const button = (words: string, press = open) => (
    <Button kind={display ? "plain" : "main"} disabled={isBusy} onClick={press}>
      {isBusy ? "One moment" : words}
    </Button>
  );
  const about = () => {
    if (isWindow) return "Display window closed.";
    if (where === "other") return "Waiting for the display page to open.";
    return isOurs ? "Waiting for the display page. If it didn't open, try again." : "Not connected.";
  };
  const row = () => {
    if (holder && holder.id !== display?.id && (!display || isOurs))
      return (
        <Row
          title={holder.title}
          about="This monitor already shows a screen. Replace it with your new screen?"
          actions={<Button onClick={() => come(holder.id)}>Replace screen</Button>}
        />
      );
    if (isToCome)
      return (
        <Row
          state={display ? (isOn ? "ok" : "none") : undefined}
          title={display?.title ?? size.title}
          about="Sidegrid opens a full-screen window on this monitor."
          actions={button("Show here", openThere)}
        />
      );
    if (target && display && isWindow) {
      const isTaken = !isOurs && monitorOf(kept, monitors) === target;
      const state = isOn ? "Display active." : "Opening display window…";
      return (
        <Row
          state={isOn ? "ok" : "none"}
          title={display.title}
          about={isTaken ? "The existing display on this monitor will show your new screen." : state}
        />
      );
    }
    if (isOn) return <Row state="ok" title={display.title} about="Display active." />;
    if (display)
      return (
        <Row
          state="none"
          title={display.title}
          about={about()}
          actions={where === "here" && isOurs && !isWindow && button("Reopen")}
        />
      );
    if (where === "here")
      return (
        <Row
          title={isMonitor ? size.title : THIS_PC}
          about="This display opens in your browser."
          actions={button("Open in browser")}
        />
      );
    return (
      <Row
        title="Another device"
        about="Enter the code shown in the device's browser to pair it."
        actions={<Button onClick={() => setLetting(true)}>Pair device</Button>}
      />
    );
  };
  return (
    <>
      <Segments
        label="Location"
        options={WHERE}
        value={where}
        // The display is where it was: another one is chosen for the new place.
        onValue={(next) => next !== where && put({ where: next, size: undefined, display: "" })}
      />
      {!made && (
        <Sizes
          legend={isMonitor ? "Monitor" : "Screen size"}
          sizes={sizesFor(chosen, monitors)}
          value={size.id}
          // A window of somebody's own stays on its monitor, so for another one it is no longer meant.
          onValue={(id) => put({ size: id, ...(inApp && isWindow && !isOurs && { display: "" }) })}
          own={isMonitor ? undefined : own}
          onOwn={(change) => put({ own: change(own) })}
        />
      )}
      {where === "later" && (
        <p className={styles.dim}>Your new screen will use this size. Add a display later in Screens.</p>
      )}
      {where === "other" && !others && (
        <Note>
          <p>
            Only this PC can open a display's page now. To use a tablet or a phone, turn on “Let other devices connect”
            in Settings, under Network, and come back: what you chose here stays.
          </p>
          <Button onClick={() => openSettings()}>Open Settings</Button>
        </Note>
      )}
      {where !== "later" && displays.length > 0 && (
        <Field label="The new screen goes on">
          <Choice
            value={display?.id ?? ""}
            options={[
              { value: "", title: "A new display" },
              ...displays.map(({ id, title }) => ({ value: id, title })),
            ]}
            // Its own size comes first where that is known. Otherwise what was chosen stays.
            onChange={({ target: { value } }) => put({ display: value, ...(sizeOn(value) && { size: undefined }) })}
          />
        </Field>
      )}
      {(where === "here" || (where === "other" && (others || display))) && (
        <div role="status" aria-label="The display">
          <Rows label="The display">{row()}</Rows>
        </div>
      )}
      {!made && on && (on.width !== size.width || on.height !== size.height) && (
        <Note>
          {`${display?.title ?? on.title} is ${on.width} × ${on.height}. Other sizes scale to fit and may leave blank edges.`}
        </Note>
      )}
      {target?.main && <Note>{ON_MAIN}</Note>}
      {none && <Note>{none}</Note>}
      {where === "here" && !target && display && isOurs && !isWindow && (
        <ol className={styles.steps}>
          {monitors.length > 1 && <li>Drag the browser's window onto {size.title}.</li>}
          <li>Press F11 to enter or exit full screen.</li>
        </ol>
      )}
      {said && <Note kind="alert">{said}</Note>}
      {isLetting && (
        <LetIn
          displays={[...displays]}
          others={others}
          onClose={() => setLetting(false)}
          onDone={(_, id, isOpen) => {
            if (!isOpen) return void look();
            setLetting(false);
            come(id);
          }}
        />
      )}
    </>
  );
}

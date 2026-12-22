import { useState } from "react";
import type { WireDisplay } from "../../formats/types.ts";
import { Button } from "../../ui/button.tsx";
import { Choice } from "../../ui/choice.tsx";
import { Field } from "../../ui/field.tsx";
import { Note } from "../../ui/note.tsx";
import { Row, Rows } from "../../ui/rows.tsx";
import { Segments } from "../../ui/segments.tsx";
import { MINE } from "../files/whole.ts";
import { openSettings } from "../frame/app.ts";
import { look } from "../frame/displays.ts";
import { LetIn } from "../pick/display/let-in.tsx";
import { type Size, Sizes } from "../pick/screen/sizes.tsx";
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
  monitors: Size[];
  displays: readonly WireDisplay[];
  /** The one that shows the screen. */
  display: WireDisplay | undefined;
  /** Its page can be opened from here: it was before, or it was left behind when the first start was cut off. */
  isOurs: boolean;
  /** Other devices may connect. */
  others: boolean;
  /** The id of the screen, once it is made. */
  made: string | undefined;
}

export function Display({ chosen, put, monitors, displays, display, isOurs, others, made }: Props) {
  const [isLetting, setLetting] = useState(false);
  const [isBusy, setBusy] = useState(false);
  const [said, setSaid] = useState<string>();
  const { where, own, ours } = chosen;
  const size = sizeOf(chosen, monitors);
  const isMonitor = where === "here" && monitors.length > 0;
  const isOn = display !== undefined && display.connections > 0;

  const come = (id: string, more?: Partial<Chosen>) => {
    put({ display: id, ...more });
    void look();
  };
  const open = async () => {
    setBusy(true);
    setSaid(undefined);
    const again = display && isOurs ? { display: display.id } : {};
    const screen = made && { screen: MINE + made };
    setSaid(
      await openHere({ title: isMonitor ? size.title : THIS_PC, ...again, ...screen }, (id) =>
        come(id, { ours: [...ours, id] }),
      ),
    );
    setBusy(false);
  };
  const button = (words: string) => (
    <Button kind={display ? "plain" : "main"} disabled={isBusy} onClick={open}>
      {isBusy ? "One moment" : words}
    </Button>
  );
  const about = () => {
    if (where === "other") return "Waiting for its page.";
    return isOurs ? "Waiting for its page. If your browser shows none, open it again." : "Not connected.";
  };
  const row = () => {
    if (isOn) return <Row state="ok" title={display.title} about="It is on." />;
    if (display)
      return (
        <Row
          state="none"
          title={display.title}
          about={about()}
          actions={where === "here" && isOurs && button("Open it again")}
        />
      );
    if (where === "here")
      return (
        <Row
          title={isMonitor ? size.title : THIS_PC}
          about="A display is a page in your browser."
          actions={button("Open it")}
        />
      );
    return (
      <Row
        title="Another device"
        about="Its browser shows a code, and with that code you let it in here."
        actions={<Button onClick={() => setLetting(true)}>Let it in</Button>}
      />
    );
  };
  return (
    <>
      <Segments
        label="Where it is"
        options={WHERE}
        value={where}
        // The display is where it was: another one is chosen for the new place.
        onValue={(next) => next !== where && put({ where: next, size: undefined, display: "" })}
      />
      {!made && (
        <Sizes
          legend={isMonitor ? "Which monitor" : "How large it is"}
          sizes={sizesFor(where, monitors)}
          value={size.id}
          onValue={(id) => put({ size: id })}
          own={isMonitor ? undefined : own}
          onOwn={(change) => put({ own: change(own) })}
        />
      )}
      {where === "later" && (
        <p className={styles.dim}>
          The screen is made in this size. A display for it can be added in Screens at any time.
        </p>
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
            onChange={({ target }) => put({ display: target.value })}
          />
        </Field>
      )}
      {(where === "here" || (where === "other" && (others || display))) && (
        <div role="status" aria-label="The display">
          <Rows label="The display">{row()}</Rows>
        </div>
      )}
      {where === "here" && display && isOurs && (
        <ol className={styles.steps}>
          {monitors.length > 1 && <li>Drag the browser's window onto {size.title}.</li>}
          <li>Press F11 there: the page fills the monitor. F11 brings the window back.</li>
        </ol>
      )}
      {said && <Note kind="alert">{said}</Note>}
      {isLetting && (
        <LetIn
          displays={[...displays]}
          others={others}
          onClose={() => setLetting(false)}
          onDone={(_, id) => {
            setLetting(false);
            come(id);
          }}
        />
      )}
    </>
  );
}

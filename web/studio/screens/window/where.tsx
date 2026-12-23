import { useState } from "react";
import type { Display, Displays } from "../../../formats/types.ts";
import { Button, Buttons } from "../../../ui/button.tsx";
import { Group } from "../../../ui/details.tsx";
import { Note } from "../../../ui/note.tsx";
import type { Doc } from "../../files/document.ts";
import { look } from "../../frame/displays.ts";
import { holderOf, monitorOf, useMonitorsNow, whyNone } from "../../pick/display/window.ts";
import { InProgram } from "./address.tsx";
import { OnMonitor } from "./monitor.tsx";
import styles from "./window.module.css";

/** Where a display is: a window of the app on one of the monitors, or a page. */
export function Where({ own, isPaired, file }: { own: Display; isPaired: boolean; file: Doc<Displays> }) {
  const [changes, setChanges] = useState<"monitor" | "program">();
  const close = () => setChanges(undefined);
  const isWindow = own.kind === "window";
  return (
    <Group title="Where it is" help="displays">
      {isWindow ? (
        <OnWhich own={own} all={file.state().doc?.displays ?? []} />
      ) : (
        <span className={styles.lead}>A page in a browser or in another program.</span>
      )}
      <Buttons>
        <Button onClick={() => setChanges("monitor")}>
          {isWindow ? "Another monitor" : "On a monitor of this PC"}
        </Button>
        <Button onClick={() => setChanges("program")}>In InfoPanel or Rust Panel</Button>
      </Buttons>
      {changes === "monitor" && (
        <OnMonitor
          file={file}
          own={own}
          onClose={close}
          onDone={() => {
            close();
            void look();
          }}
        />
      )}
      {changes === "program" && (
        <InProgram file={file} own={own} isPaired={isPaired} onClose={close} onMade={() => void look()} />
      )}
    </Group>
  );
}

function OnWhich({ own, all }: { own: Display; all: readonly Display[] }) {
  const monitors = useMonitorsNow();
  const monitor = monitors && monitorOf(own, monitors);
  const isAway = monitors && !monitor;
  const holder = monitor && !monitor.shared && holderOf(monitor, all, monitors);
  return (
    <>
      <span>A window on {own.monitor}.</span>
      {isAway && (
        <Note>
          This monitor isn't on, so there is no window. It comes back with the monitor. On another socket Windows takes
          it for another one: choose it again then.
        </Note>
      )}
      {holder && holder.id !== own.id && <Note>There is no window now: “{holder.title}” is shown there.</Note>}
      {monitor?.shared && <Note>There is no window now. {whyNone(monitor)}</Note>}
    </>
  );
}

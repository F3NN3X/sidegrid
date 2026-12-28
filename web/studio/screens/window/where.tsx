import { useState } from "react";
import type { Display, Displays } from "../../../formats/types.ts";
import { Button, Buttons } from "../../../ui/button.tsx";
import { Group } from "../../../ui/details.tsx";
import { Note } from "../../../ui/note.tsx";
import type { Doc } from "../../files/document.ts";
import { look } from "../../frame/displays.ts";
import { holderOf, monitorOf, useMonitorsNow, whyNone } from "../../pick/display/window.ts";
import { InProgram } from "./address.tsx";
import type { Moved } from "./fits.tsx";
import type { Instead } from "./instead.ts";
import { InsteadNote } from "./instead-note.tsx";
import { OnMonitor } from "./monitor.tsx";
import { type Panel, panelOf } from "./shown-by.ts";
import { ShownByNote } from "./shown-by-note.tsx";
import { TakenNote } from "./taken-note.tsx";
import styles from "./window.module.css";

interface Props {
  own: Display;
  isPaired: boolean;
  isOpen: boolean;
  file: Doc<Displays>;
  /** What Rust Panel shows. Undefined: nobody knows yet. */
  panels: readonly Panel[] | undefined;
  /** The monitor that may be there in place of its own. */
  instead?: Instead;
  onNotInstead: () => void;
  onMoved: (moved: Moved) => void;
}

/** Where a display is: a window of the app on one of the monitors, or a page. */
export function Where({ own, isPaired, isOpen, file, panels, instead, onNotInstead, onMoved }: Props) {
  const [changes, setChanges] = useState<"monitor" | "program">();
  const close = () => setChanges(undefined);
  const isWindow = own.kind === "window";
  const panel = isWindow ? undefined : panelOf(own.id, panels);
  return (
    <Group title="Where it is" help="displays">
      {isWindow ? (
        <>
          <OnWhich own={own} all={file.state().doc?.displays ?? []} isAsked={instead !== undefined} />
          {instead && <InsteadNote instead={instead} file={file} onNo={onNotInstead} onMoved={onMoved} />}
        </>
      ) : (
        <>
          {panel ? (
            <ShownByNote panel={panel} isOpen={isOpen} />
          ) : (
            <span className={styles.lead}>A page in a browser or in another program.</span>
          )}
          {own.taken && !isOpen && !panel && (
            <TakenNote own={own} taken={own.taken} file={file} isFree={panels !== undefined} />
          )}
        </>
      )}
      <Buttons>
        <Button onClick={() => setChanges("monitor")}>
          {isWindow ? "Another monitor" : "On a monitor of this PC"}
        </Button>
        <Button onClick={() => setChanges("program")}>In Rust Panel</Button>
      </Buttons>
      {changes === "monitor" && (
        <OnMonitor
          file={file}
          own={own}
          onClose={close}
          onDone={(_, moved) => {
            close();
            void look();
            if (moved) onMoved(moved);
          }}
        />
      )}
      {changes === "program" && (
        <InProgram file={file} own={own} isPaired={isPaired} onClose={close} onMade={() => void look()} />
      )}
    </Group>
  );
}

function OnWhich({ own, all, isAsked }: { own: Display; all: readonly Display[]; isAsked: boolean }) {
  const monitors = useMonitorsNow();
  const monitor = monitors && monitorOf(own, monitors);
  const isAway = monitors && !monitor;
  const holder = monitor && !monitor.shared && holderOf(monitor, all, monitors);
  return (
    <>
      <span>A window on {own.monitor}.</span>
      {isAway && !isAsked && (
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

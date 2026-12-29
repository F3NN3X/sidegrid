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
import { panelOf, type Seen, type Takeover } from "./shown-by.ts";
import { ShownByNote } from "./shown-by-note.tsx";
import { TakenNote } from "./taken-note.tsx";
import styles from "./window.module.css";

interface Props {
  own: Display;
  isPaired: boolean;
  isOpen: boolean;
  file: Doc<Displays>;
  /** What Rust Panel shows. */
  seen: Seen;
  takeover: Takeover;
  /** The monitor that may be there in place of its own. */
  instead?: Instead;
  onNotInstead: () => void;
  onInsteadOver: () => void;
  onMoved: (moved: Moved) => void;
}

/** Where a display is: a window of the app on one of the monitors, or a page. */
export function Where({
  own,
  isPaired,
  isOpen,
  file,
  seen,
  takeover,
  instead,
  onNotInstead,
  onInsteadOver,
  onMoved,
}: Props) {
  const [changes, setChanges] = useState<"monitor" | "program">();
  const close = () => setChanges(undefined);
  const isWindow = own.kind === "window";
  const { now, take } = takeover;
  const going = now?.display === own.id ? now : undefined;
  const isGoing = going?.isBusy === true;
  // On the way it is a window, and nobody is asked for a moment: the note stays as it was, also until it is known again after a failure.
  const kept = isGoing || (!isWindow && going && !seen.panels) ? going?.panel : undefined;
  const panel = kept ?? (isWindow || isGoing ? undefined : panelOf(own.id, seen));
  return (
    <Group title="Location" help="displays">
      {panel && (
        <ShownByNote
          panel={panel}
          isOpen={isOpen}
          isGoing={isGoing}
          hasFailed={going !== undefined && !isGoing}
          isOff={now?.isBusy === true}
          onTake={() => take(own.id, panel)}
        />
      )}
      {isGoing && !panel && <Note kind="status">Opening display window…</Note>}
      {!isGoing && isWindow && (
        <>
          <OnWhich
            own={own}
            all={file.state().doc?.displays ?? []}
            isAsked={instead !== undefined && !instead.isOver}
          />
          {instead && (
            <InsteadNote instead={instead} file={file} onNo={onNotInstead} onOver={onInsteadOver} onMoved={onMoved} />
          )}
        </>
      )}
      {!isGoing && !isWindow && !panel && (
        <>
          <span className={styles.lead}>A page in a browser or in another program.</span>
          {own.taken && !isOpen && (seen.panels || seen.isSilent) && (
            <TakenNote
              own={own}
              taken={own.taken}
              file={file}
              isSilent={seen.isSilent}
              isOff={now?.isBusy === true}
              hasFailed={going !== undefined}
              onBack={() => take(own.id)}
            />
          )}
        </>
      )}
      {going?.said && <Note kind="alert">{going.said}</Note>}
      <Buttons>
        <Button disabled={isGoing} onClick={() => setChanges("monitor")}>
          {isWindow ? "Another monitor" : "Monitor on this PC"}
        </Button>
        <Button disabled={isGoing} onClick={() => setChanges("program")}>
          In Rust Panel
        </Button>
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
          This monitor isn't on, so there is no window. It comes back with the monitor. If you connect it to another
          port, Windows treats it as a new monitor, so choose it again.
        </Note>
      )}
      {holder && holder.id !== own.id && <Note>There is no window now: “{holder.title}” is shown there.</Note>}
      {monitor?.shared && <Note>There is no window now. {whyNone(monitor)}</Note>}
    </>
  );
}

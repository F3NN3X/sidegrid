import { useEffect, useRef } from "react";
import type { Display, Displays } from "../../../formats/types.ts";
import { Button, Buttons } from "../../../ui/button.tsx";
import { Note } from "../../../ui/note.tsx";
import type { Doc } from "../../files/document.ts";
import { holderOf, monitorOf, useMonitorsNow, whyNone } from "../../pick/display/window.ts";
import { focusBack } from "./shown-by.ts";

interface Props {
  own: Display;
  taken: NonNullable<Display["taken"]>;
  file: Doc<Displays>;
  /** Rust Panel doesn't say whether it has a panel for it. */
  isSilent: boolean;
  /** A display changes places now. */
  isOff: boolean;
  /** The button was pressed and nothing came of it: it gets the focus back that went with it. */
  hasFailed: boolean;
  /** The server asks Rust Panel first: a panel can be open there also when its page isn't connected. */
  onBack: () => void;
}

/** Rust Panel took the display over and doesn't show it now, as when it was closed: nobody does then. Leads back to a window on the same monitor. */
export function TakenNote({ own, taken, file, isSilent, isOff, hasFailed, onBack }: Props) {
  const button = useRef<HTMLButtonElement>(null);
  const monitors = useMonitorsNow();
  const monitor = monitors && monitorOf({ ...own, ...taken }, monitors);
  const holder = monitor && holderOf(monitor, file.state().doc?.displays ?? [], monitors);
  const canBe = !isSilent && monitor !== undefined && !holder && !whyNone(monitor);
  // The button is there again only once the monitors are known.
  useEffect(() => {
    if (hasFailed && canBe) focusBack(button.current);
  }, [hasFailed, canBe]);
  if (isSilent) {
    return (
      <Note>
        This display was moved to Rust Panel on “{taken.monitor}”, and its page isn't connected now. Rust Panel doesn't
        answer at the moment, so it isn't known whether it is open there. If this stays, close Rust Panel and start it
        again.
      </Note>
    );
  }
  return (
    <Note>
      <p>
        Nothing shows this display now. It was moved to Rust Panel on “{taken.monitor}”, and isn't open there. Start
        Rust Panel, or have Sidegrid show it again.
        {holder && ` “${holder.title}” has that monitor now, so choose another one.`}
        {monitors && !monitor && " That monitor isn't on."}
      </p>
      {canBe && (
        <Buttons>
          <Button ref={button} disabled={isOff} onClick={onBack}>
            Show it with Sidegrid
          </Button>
        </Buttons>
      )}
    </Note>
  );
}

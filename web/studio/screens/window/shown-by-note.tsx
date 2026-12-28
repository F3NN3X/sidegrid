import { useRef } from "react";
import { Button, Buttons } from "../../../ui/button.tsx";
import { Note } from "../../../ui/note.tsx";
import { type Panel, useFocusBack } from "./shown-by.ts";

interface Props {
  panel: Panel;
  /** Its page is connected. */
  isOpen: boolean;
  /** It gets a window of Sidegrid's now. */
  isGoing: boolean;
  /** That was tried, and nothing came of it. */
  hasFailed: boolean;
  /** Another display does. */
  isOff: boolean;
  onTake: () => void;
}

/** Rust Panel shows this display. Leads to a window of Sidegrid's in its place. */
export function ShownByNote({ panel, isOpen, isGoing, hasFailed, isOff, onTake }: Props) {
  const button = useRef<HTMLButtonElement>(null);
  useFocusBack(button, hasFailed);
  return (
    <Note>
      <p>
        Shown by Rust Panel{panel.monitor && `, on “${panel.monitor}”`}. Sidegrid opens no window for it.
        {!isOpen && !isGoing && " Its page isn't connected now."}
      </p>
      <p>
        {panel.fills
          ? "Rust Panel closes its panel first, then a window opens in its place and fills the monitor. The display keeps its screen and settings, and you can switch back in Rust Panel."
          : "Its panel doesn't fill the monitor. To have a window of Sidegrid's instead, turn off “Show this panel” in Rust Panel first."}
      </p>
      {panel.fills && (
        <Buttons>
          <Button ref={button} kind="main" disabled={isGoing || isOff} onClick={onTake}>
            {isGoing ? "One moment…" : "Show it with Sidegrid instead"}
          </Button>
        </Buttons>
      )}
    </Note>
  );
}

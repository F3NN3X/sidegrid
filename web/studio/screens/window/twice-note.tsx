import { useRef, useState } from "react";
import { Ask } from "../../../ui/ask.tsx";
import { Button, Buttons } from "../../../ui/button.tsx";
import { Note } from "../../../ui/note.tsx";
import type { Twice } from "./twice.ts";

interface Props {
  twice: Twice;
  /** Takes the window off the monitor. Its display stays, with its settings. */
  onClose: () => Promise<unknown>;
  /** It is meant so. */
  onMeant: () => void;
}

/** Says that a monitor shows Sidegrid twice, and what helps. Rust Panel is never touched: its part is only said. */
export function TwiceNote({ twice: { window, page }, onClose, onMeant }: Props) {
  const [asks, setAsks] = useState(false);
  const [isBusy, setBusy] = useState(false);
  const by = useRef<HTMLButtonElement>(null);
  const close = async () => {
    setBusy(true);
    await onClose();
    setBusy(false);
    setAsks(false);
  };
  return (
    <Note>
      <p>
        “{window.monitor}” shows Sidegrid twice: “{window.title}” in a window of its own, and “{page.title}” in Rust
        Panel. One lies over the other, and what is hidden costs power for nothing. A touch that Sidegrid reads over USB
        gets to only one of them, and that can be the hidden one.
      </p>
      <p>
        To keep Rust Panel, close the window here. To keep the window, open the settings of Rust Panel, choose the panel
        on the left, and turn off <b>Show this panel</b>.
      </p>
      {asks ? (
        <Ask by={by} yes="Close the window" busy={isBusy} onYes={() => void close()} onNo={() => setAsks(false)}>
          “{window.title}” is on no monitor then. Its settings stay.
          {window.panel &&
            ` Its touchscreen stays with it: to have it for “${page.title}”, set up touch there and take it over.`}
        </Ask>
      ) : (
        <Buttons>
          <Button ref={by} onClick={() => setAsks(true)}>
            Close the window of “{window.title}”
          </Button>
          <Button onClick={onMeant}>It is meant so</Button>
        </Buttons>
      )}
    </Note>
  );
}

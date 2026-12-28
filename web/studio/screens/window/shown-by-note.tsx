import { useState } from "react";
import { Button, Buttons } from "../../../ui/button.tsx";
import { Note } from "../../../ui/note.tsx";
import { look } from "../../frame/displays.ts";
import { type Panel, showHere } from "./shown-by.ts";

/** Rust Panel shows this display. Leads to a window of Sidegrid's in its place. */
export function ShownByNote({ panel, isOpen }: { panel: Panel; isOpen: boolean }) {
  const [said, setSaid] = useState("");
  const [isBusy, setBusy] = useState(false);
  const take = async () => {
    setBusy(true);
    setSaid(await showHere({ panel: panel.panel, display: panel.display }));
    setBusy(false);
    void look();
  };
  return (
    <Note>
      <p>
        Shown by Rust Panel, on “{panel.monitor}”. Sidegrid opens no window for it.
        {!isOpen && " Its page isn't connected now."}
      </p>
      <p>
        {panel.fills
          ? "Rust Panel closes its panel first, then a window opens in its place and fills the monitor. The display keeps its screen and settings, and you can switch back in Rust Panel."
          : "Its panel doesn't fill the monitor. To have a window of Sidegrid's instead, turn off “Show this panel” in Rust Panel first."}
      </p>
      {panel.fills && (
        <Buttons>
          <Button kind="main" disabled={isBusy} onClick={() => void take()}>
            {isBusy ? "One moment…" : "Show it with Sidegrid instead"}
          </Button>
        </Buttons>
      )}
      {said && <p role="alert">{said}</p>}
    </Note>
  );
}

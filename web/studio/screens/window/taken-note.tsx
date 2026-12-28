import { useCallback, useState } from "react";
import type { Display, Displays, WireShownBy } from "../../../formats/types.ts";
import { Button, Buttons } from "../../../ui/button.tsx";
import { Note } from "../../../ui/note.tsx";
import type { Doc } from "../../files/document.ts";
import { look } from "../../frame/displays.ts";
import { useEvery } from "../../frame/every.ts";
import { holderOf, monitorOf, useMonitorsNow, whyNone } from "../../pick/display/window.ts";
import { ask, whyNot } from "../../server.ts";

const EVERY = 3000;

interface Props {
  own: Display;
  taken: NonNullable<Display["taken"]>;
  file: Doc<Displays>;
}

/** Rust Panel took the display over and doesn't show it now, as when it was closed: nobody does then. Leads back to a window on the same monitor. */
export function TakenNote({ own, taken, file }: Props) {
  const [said, setSaid] = useState("");
  const [isBusy, setBusy] = useState(false);
  const monitors = useMonitorsNow();
  const monitor = monitors && monitorOf({ ...own, ...taken }, monitors);
  const holder = monitor && holderOf(monitor, file.state().doc?.displays ?? [], monitors);
  const isFree = monitor && !holder && !whyNone(monitor);
  /** Whether Rust Panel has a panel for it. Undefined: nobody knows yet. */
  const [hasPanel, setHasPanel] = useState<boolean>();
  const read = useCallback(async () => {
    try {
      const answer = await ask("/api/shown-by");
      if (!answer.ok) return;
      const { panels } = (await answer.json()) as WireShownBy;
      setHasPanel(panels.some(({ display }) => display === own.id));
    } catch {
      // It is asked for again soon.
    }
  }, [own.id]);
  useEvery(EVERY, read);
  /** The server asks Rust Panel first: a panel can be open there also when its page isn't connected. */
  const back = async () => {
    setBusy(true);
    try {
      const answer = await ask("/api/shown-by/sidegrid", { method: "POST", body: JSON.stringify({ display: own.id }) });
      setSaid(answer.ok ? "" : await whyNot(answer));
    } catch {
      setSaid("The server doesn't answer. Try it again.");
    }
    setBusy(false);
    void look();
  };
  if (hasPanel) {
    return <Note>Rust Panel has a panel for this display on “{taken.monitor}”, but its page isn't connected now.</Note>;
  }
  return (
    <Note>
      <p>
        Nothing shows this display now. It was moved to Rust Panel on “{taken.monitor}”, and isn't open there. Start
        Rust Panel, or have Sidegrid show it again.
        {holder && ` “${holder.title}” has that monitor now, so choose another one.`}
        {monitors && !monitor && " That monitor isn't on."}
      </p>
      {isFree && hasPanel === false && (
        <Buttons>
          <Button disabled={isBusy} onClick={() => void back()}>
            Show it with Sidegrid
          </Button>
        </Buttons>
      )}
      {said && <p role="alert">{said}</p>}
    </Note>
  );
}

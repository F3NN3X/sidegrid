import { useState } from "react";
import type { Display, Displays } from "../../../formats/types.ts";
import { Button, Buttons } from "../../../ui/button.tsx";
import { Note } from "../../../ui/note.tsx";
import type { Doc } from "../../files/document.ts";
import { look } from "../../frame/displays.ts";
import { holderOf, monitorOf, save, useMonitorsNow, whyNone, windowOn } from "../../pick/display/window.ts";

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
  const back = async () => {
    if (!monitor) return;
    setBusy(true);
    const done = await save(file, own.id, windowOn(monitor));
    setBusy(false);
    if ("why" in done) return setSaid(done.why);
    void look();
  };
  return (
    <Note>
      <p>
        Nothing shows this display now. It was moved to Rust Panel on “{taken.monitor}”, and isn't open there. Start
        Rust Panel, or have Sidegrid show it again.
        {holder && ` “${holder.title}” has that monitor now, so choose another one.`}
        {monitors && !monitor && " That monitor isn't on."}
      </p>
      {isFree && (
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

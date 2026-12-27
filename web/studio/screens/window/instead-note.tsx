import { useState } from "react";
import type { Displays } from "../../../formats/types.ts";
import { Button, Buttons } from "../../../ui/button.tsx";
import { Note } from "../../../ui/note.tsx";
import type { Doc } from "../../files/document.ts";
import { look } from "../../frame/displays.ts";
import { save, windowOn } from "../../pick/display/window.ts";
import type { Moved } from "./fits.tsx";
import { type Instead, isStill } from "./instead.ts";

interface Props {
  instead: Instead;
  file: Doc<Displays>;
  /** It stands among all displays, and not with those of its own. */
  isNamed?: boolean;
  onNo: () => void;
  onMoved: (moved: Moved) => void;
}

/** Asks whether a new monitor is there in the place of the one a display had. */
export function InsteadNote({ instead, file, isNamed, onNo, onMoved }: Props) {
  const { own, monitor } = instead;
  const [said, setSaid] = useState("");
  const [isBusy, setBusy] = useState(false);
  const use = async () => {
    setBusy(true);
    if (!(await isStill(instead, file.state().doc?.displays ?? []))) {
      setBusy(false);
      return setSaid(
        "Something changed just now, so nothing was done. Look at which monitors are on, and try it again.",
      );
    }
    const done = await save(file, own.id, windowOn(monitor));
    setBusy(false);
    if ("why" in done) return setSaid(done.why);
    void look();
    onMoved({ before: own, monitor });
  };
  return (
    <Note>
      <p>
        {isNamed ? `The monitor of “${own.title}”, “${own.monitor}”, isn't on.` : `“${own.monitor}” isn't on.`} There is
        another monitor: {monitor.title || "Monitor"}, {monitor.width} × {monitor.height}. Is it in its place?
      </p>
      <Buttons>
        <Button disabled={isBusy} onClick={() => void use()}>
          {isNamed ? `Use it for “${own.title}”` : "Use it for this display"}
        </Button>
        <Button disabled={isBusy} onClick={onNo}>
          No, it is another one
        </Button>
      </Buttons>
      {said && <p role="alert">{said}</p>}
    </Note>
  );
}

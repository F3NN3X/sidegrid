// An alert over the page: a card at its place, a banner across it, or all of it. Which one, and for how long, is what the server says.
import { type CSSProperties, useEffect, useState } from "react";
import type { WireAlert } from "../../../formats/types";
import { type Reads, useOwnScope } from "../scope";
import { useSeen } from "../seen";
import { wordsOf } from "../words";

/** Milliseconds the server has to say itself that it is over. */
const GRACE = 1500;

/** The alert to show. With the connection lost nobody says that its time is over, so it goes by itself. */
function useAlert(told: WireAlert | undefined): WireAlert | undefined {
  const [gone, setGone] = useState<WireAlert>();
  useEffect(() => {
    if (told?.left === undefined) return;
    const timer = setTimeout(() => setGone(told), told.left + GRACE);
    return () => clearTimeout(timer);
  }, [told]);
  return told === gone ? undefined : told;
}

const LOOKS = ["banner", "full"];
const PLACES = ["tl", "t", "tr", "l", "c", "r", "bl", "b", "br"];
/** How large it is beside the usual one. */
const SIZES: Record<string, number> = { S: 0.8, M: 1, L: 1.3 };

/** `clear` is how much of the top the island takes, in px. */
export function Alert({ alert: told, clear, ...reads }: Reads & { alert?: WireAlert; clear: number }) {
  const scope = useOwnScope("alert", reads);
  const [alert, seen] = useSeen(useAlert(told), scope.source);
  if (!alert) return null;
  const { title, severity, look } = alert;
  const words = wordsOf(alert.text, reads.known, reads.units, scope.source.clock.now());
  const at = PLACES.includes(look.at) ? look.at : "t";
  const style = LOOKS.includes(look.style) ? look.style : "card";
  return (
    <>
      {look.behind !== "nothing" && <div className="behind" data-how={look.behind} />}
      <div
        className="alert"
        data-part="alert"
        data-state={severity}
        data-look={style}
        data-at={at}
        role="alert"
        style={{ "--large": SIZES[look.size] ?? 1, "--clear": `${clear}px` } as CSSProperties}
      >
        <div className="words">
          <strong dir="auto">{title}</strong>
          {words !== title && <span dir="auto">{words}</span>}
        </div>
        <button type="button" {...seen}>
          <span className="seen">Seen</span>
        </button>
      </div>
    </>
  );
}

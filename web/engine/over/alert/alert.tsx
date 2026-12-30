// An alert over the page: a card at its place, a banner across it, or all of it. Which one, and for how long, is what the server says. A
// touch anywhere on it says that somebody has seen it.
import { type CSSProperties, useContext, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { WireAlert } from "../../../formats/types";
import type { Fingers } from "../../actions/fingers";
import { Icon } from "../../icons/icon";
import { Dark } from "../../seen";
import { Sign } from "../island/sign";
import { useAsk } from "../panels";
import { type Reads, useOwnScope } from "../scope";
import { useGone } from "../seen";
import { wordsOf } from "../words";
import { useRoom } from "./room";
import { useShut } from "./shut";
import { Age, Runs } from "./time";
import { useTouch } from "./touch";

/** Milliseconds the server has to say itself that it is over. */
const GRACE = 1500;
/** Milliseconds it takes to go, as alert.css has it. */
const GOES = 200;

/** The alert to show, and when its time is over, by the page's own clock. With the connection lost nobody says that, so it goes by itself. */
function useAlert(told: WireAlert | undefined): { alert?: WireAlert; ends?: number } {
  const [gone, setGone] = useState<WireAlert>();
  const ends = useMemo(() => (told?.left === undefined ? undefined : performance.now() + told.left), [told]);
  useEffect(() => {
    if (ends === undefined) return;
    const timer = setTimeout(() => setGone(told), ends - performance.now() + GRACE);
    return () => clearTimeout(timer);
  }, [told, ends]);
  return told === gone ? {} : { alert: told, ends };
}

/** Keeps the last one for the moment it takes to go. */
function useLast(now: WireAlert | undefined, isStill: boolean): WireAlert | undefined {
  const [last, setLast] = useState(now);
  if (now && now !== last) setLast(now);
  const isOver = now === undefined;
  useEffect(() => {
    if (!isOver) return;
    const timer = setTimeout(() => setLast(undefined), GOES);
    return () => clearTimeout(timer);
  }, [isOver]);
  return now ?? (isStill ? undefined : last);
}

const LOOKS = ["banner", "full"];
const PLACES = ["tl", "t", "tr", "l", "c", "r", "bl", "b", "br"];
/** How large it is beside the usual one. */
const SIZES: Record<string, number> = { S: 0.8, M: 1, L: 1.3 };

/** A finger that comes down beside the alert does nothing to the page under it, and turns none. */
const NOTHING = { start: () => ({ isUsed: () => true, end: () => {} }) };
function Behind(props: { how: string; isStill: boolean; isGoing: boolean; fingers: Fingers }) {
  const { how, isStill, isGoing, fingers } = props;
  const ref = useMemo(() => (node: Element | null) => (node ? fingers.add(node, NOTHING) : undefined), [fingers]);
  return (
    <div
      className="behind"
      data-how={how}
      data-moves={isStill ? undefined : ""}
      data-goes={isGoing ? "" : undefined}
      ref={ref}
    />
  );
}

interface Given extends Reads {
  alert?: WireAlert;
  /** Nothing of this display moves that doesn't have to. */
  isCalm: boolean;
  /** What an agent asks is open over it. */
  isUnder: boolean;
}

export function Alert({ alert: told, isCalm, isUnder, ...reads }: Given) {
  const scope = useOwnScope("alert", reads);
  const { fingers, source } = scope;
  const isStill = useContext(Dark) || isCalm;
  const { alert: timed, ends } = useAlert(told);
  const [now, seen] = useGone(timed, source);
  const alert = useLast(now, isStill);
  const isFull = alert?.look.style === "full";
  const covers = isFull || (alert !== undefined && alert.look.behind !== "nothing");
  const node = useRef<HTMLDivElement>(null);
  const ask = useAsk(scope);
  const { ref: touch, laid } = useTouch(node, now, {
    fingers,
    seen,
    covers,
    isUnder,
    asks: isFull && ask !== undefined,
  });
  // The island is before it in the page, so a rule can't tell from the alert alone.
  useLayoutEffect(() => {
    const over = isFull ? node.current?.parentElement : undefined;
    over?.setAttribute("data-full", "");
    return () => over?.removeAttribute("data-full");
  }, [isFull]);
  useShut(node, covers && now !== undefined && !isUnder, isFull, fingers);
  useRoom(node, laid);
  if (!alert) return null;

  const { id, title, severity, icon, most, look, since, left, waiting, count, test } = alert;
  const isGoing = now === undefined;
  const words = wordsOf(alert.text, reads.known, reads.units, source.clock.now(), since);
  const style = LOOKS.includes(look.style) ? look.style : "card";
  return (
    <>
      {look.behind !== "nothing" && <Behind how={look.behind} isStill={isStill} isGoing={isGoing} fingers={fingers} />}
      <div
        className="alert"
        data-part="alert"
        data-state={severity}
        data-look={style}
        data-at={PLACES.includes(look.at) ? look.at : "t"}
        data-waits={left === undefined ? "" : undefined}
        data-moves={isStill ? undefined : ""}
        data-goes={isGoing ? "" : undefined}
        role={isGoing ? undefined : "alert"}
        style={{ "--large": SIZES[look.size] ?? 1 } as CSSProperties}
        ref={touch}
      >
        <div className="what" inert={isGoing}>
          <Sign key={`sign ${id}`} of={severity} icon={icon} scope={scope} />
          <div className="words" key={id}>
            <strong dir="auto">{title}</strong>
            {words !== "" && words !== title && (
              // It was said when it came: another number isn't read out again.
              <span className="text-of" dir="auto" aria-live="off">
                {words}
              </span>
            )}
            {most && (
              <span className="most" dir="auto" aria-live="off">
                {wordsOf(most, reads.known, reads.units, source.clock.now(), since)}
              </span>
            )}
            <small aria-hidden="true">
              {test && <b>Test</b>}
              <Age since={since} clock={source.clock} />
              {count !== undefined && <span>×{count}</span>}
              {waiting !== undefined && <span>{waiting} waiting</span>}
            </small>
          </div>
          {/* All over the page it lies on the island too, which says otherwise that an agent asks. */}
          {isFull && ask && (
            <button type="button" className="asks" ref={ask.ref}>
              <Icon name="chat" scope={scope} />
              <span dir="auto">{ask.says}</span>
            </button>
          )}
          {/* All of the alert is this key. It is for a keyboard, and says of one that waits how it goes. */}
          <button type="button" className="seen">
            <span>Seen</span>
          </button>
          {ends !== undefined && <Runs ends={ends} all={look.seconds * 1000} />}
        </div>
      </div>
    </>
  );
}

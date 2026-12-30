// The island: a small sign on an edge of the page. It says what the server says there is, beside the time while there is room, and opens for
// an alert and for a touch. Until something happens it shows the time or a few values.
import {
  type CSSProperties,
  type ReactElement,
  type ReactNode,
  type RefObject,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import type { IslandRule, Island as Spec, WireIslandShow } from "../../../formats/types";
import { DONE, deedOf } from "../../actions/run";
import { both, touches } from "../../actions/use";
import { type IslandSize, OPEN_PAD } from "../../grid/place";
import { Icon } from "../../icons/icon";
import { Mark } from "../../icons/mark";
import { useRead } from "../../read";
import type { Scope } from "../../scope";
import { Dark } from "../../seen";
import type { Look } from "../../values/readers";
import { useAsk } from "../panels";
import { type Reads, useOwnScope } from "../scope";
import { useSeen } from "../seen";
import { wordsOf } from "../words";
import { hasTime, Idle, Time } from "./idle";
import { lookOf, useFont, type Worn } from "./look";
import { type Motion, Moving } from "./move";
import { Guard, Open } from "./open";
import { useIsMark, useOpen } from "./opens";
import { Said } from "./said";
import { Sign, wordOf } from "./sign";

/** Milliseconds it takes to go, as island.css has it. */
const GOES = 200;

/** What is said, whatever the numbers in it are now. An alert is the same one whatever it says by now. */
const about = ({ from, id, text: { template, values } }: WireIslandShow) =>
  JSON.stringify(
    from === "alert" ? [from, id] : [from, id, template, values.filter(({ value }) => typeof value !== "number")],
  );

interface Around {
  node: RefObject<HTMLDivElement | null>;
  spec: Spec;
  size: IslandSize;
  style: CSSProperties;
  box?: string;
  /** What the theme's sheet has to know of its colour: see look.ts. */
  on?: Worn["on"];
  motion: Motion;
}
interface Shown {
  /** What it does now: see island.css. */
  mode: "idle" | "rule" | "open" | "ask" | "alert";
  state?: string;
  /** What is on it: with something else it moves. */
  what?: string;
  /** For the ref of what can be touched as a whole. */
  touch?: (node: Element | null) => undefined | (() => void);
  isGoing?: boolean;
  children: ReactNode;
}

function Pill({ node, spec, size, style, box, on, motion, ...shown }: Around & Shown) {
  const { mode, state, what, touch, isGoing, children } = shown;
  const { edge, thick, offset, px } = size;
  const isSide = edge === "left" || edge === "right";
  // The same one as long as the same is touched: another would take the finger off it.
  const ref = useMemo(() => {
    const own = (here: HTMLDivElement | null) => {
      node.current = here;
      return () => {
        node.current = null;
      };
    };
    return touch ? both(own, touch) : own;
  }, [node, touch]);
  const sizes = {
    "--thick": `${thick * px}px`,
    "--away": `${offset * px}px`,
    "--wide": `${size.open.width * px}px`,
    // On a side it is narrow, and may be higher.
    "--lines": isSide && mode !== "alert" ? Math.floor(size.lines * 1.7) : size.lines,
    "--open-pad": `${OPEN_PAD * px}px`,
  };
  const isAlert = mode === "alert";
  const isKey = touch !== undefined;
  return (
    <Moving node={node} motion={motion} of={`${px} ${thick} ${edge}`} what={`${mode} ${what}`}>
      <div
        className="island"
        data-part="island"
        data-edge={edge}
        data-side={isSide ? "" : undefined}
        data-open={isAlert || mode === "open" ? "" : undefined}
        data-shape={spec.shape ?? "pill"}
        data-mode={mode}
        data-asks={isAlert || mode === "ask" ? "" : undefined}
        data-touch={isKey ? "" : undefined}
        data-moves={motion === "none" ? undefined : ""}
        data-goes={isGoing ? "" : undefined}
        data-state={state}
        data-box={box}
        data-on={on}
        inert={isGoing}
        ref={ref}
        role={isAlert ? "alert" : isKey ? (mode === "open" ? "group" : "button") : undefined}
        tabIndex={isKey ? 0 : undefined}
        style={{ ...style, ...sizes } as CSSProperties}
      >
        <div className="in">{children}</div>
      </div>
    </Moving>
  );
}

/** Keeps what goes for the moment it takes to. */
function useGoing(now: ReactElement<Shown> | undefined, isStill: boolean) {
  const last = useRef<ReactElement<Shown>>(undefined);
  const [isOver, setOver] = useState(true);
  const isThere = now !== undefined;
  if (now) last.current = now;
  useEffect(() => {
    if (isThere) return setOver(false);
    const timer = setTimeout(() => {
      last.current = undefined;
      setOver(true);
    }, GOES);
    return () => clearTimeout(timer);
  }, [isThere]);
  return { going: isThere || isOver || isStill ? undefined : last.current };
}

/** What a touch does to a rule: it opens it, and then it does what the rule says. One that is open and does nothing else closes. */
function useRule(rule: IslandRule | undefined, isOpen: boolean, scope: Scope, open: (id?: string) => void) {
  return useMemo(() => {
    if (!rule) return undefined;
    const turn = (id?: string) => ({
      run: async () => {
        open(id);
        return DONE;
      },
    });
    const [does, holds] = [deedOf(rule.tap, scope), deedOf(rule.hold, scope)];
    if (!does && !holds && !rule.open) return undefined;
    const own = does && (() => deedOf(rule.tap, scope, rule.title));
    const turns = rule.open && (() => turn(isOpen ? undefined : rule.id));
    const tap = isOpen ? (own ?? turns) : (turns ?? own);
    return touches(scope.fingers, { tap, hold: holds && (() => deedOf(rule.hold, scope, rule.title)) });
  }, [rule, isOpen, scope, open]);
}

interface Given extends Reads {
  spec: Spec;
  show?: WireIslandShow;
  size: IslandSize;
  /** Nothing of this display moves that doesn't have to. */
  isCalm: boolean;
  /** The page has none, or somebody has hidden it: it is only there for an agent that waits. */
  isAway?: boolean;
}

export function Island({ spec, show: told, size, isCalm, isAway, ...reads }: Given) {
  const scope = useOwnScope("island", reads);
  const node = useRef<HTMLDivElement>(null);
  const [show, seen] = useSeen(told, scope.source);
  const isAlert = show?.from === "alert";
  const rule = isAlert ? undefined : spec.rules?.find(({ id }) => id === show?.id);
  const { id: opened, open } = useOpen(scope, node);
  const isTouched = show !== undefined && opened === show.id;
  const isMark = useIsMark(show, spec.close ?? 0) && !isTouched;
  const isOpen = rule?.open !== undefined && isTouched;
  const ofRule = useRule(rule, isOpen, scope, open);
  const alert = isAlert ? show.id : undefined;
  const ofMark = useMemo(() => {
    const run = async () => {
      open(alert);
      return DONE;
    };
    return touches(scope.fingers, { tap: () => ({ run }) });
  }, [scope, open, alert]);
  const ask = useAsk(scope);

  const isDark = useContext(Dark);
  const outfit = useRead(
    scope,
    useMemo(() => (look) => scope.worn(look), [scope]),
  );
  const worn = useMemo(() => lookOf(spec, outfit), [spec, outfit]);
  const font = useFont(spec.font, scope.source);
  const style = font ? { ...worn.style, fontFamily: `${font}, system-ui, sans-serif` } : worn.style;
  const motion = isDark || isCalm ? "none" : (spec.motion ?? "lively");
  const around = { node, spec, size, style, box: worn.box, on: worn.on, motion };

  const { known, units } = reads;
  const readWords = useMemo(
    // It asks for the time each second: how long until something goes on while nobody says anything new.
    // An alert keeps the time at which it came.
    () => (look: Look) =>
      show ? wordsOf(show.text, known, units, look.now(), show.from === "alert" ? show.since : undefined) : "",
    [show, known, units],
  );
  const words = useRead(scope, readWords);
  const time = hasTime(spec) && <Time key="time" spec={spec} scope={scope} />;
  const all = (show?.waiting ?? 0) + 1;
  const what = show && about(show);
  const inMark = isAlert && isMark && (
    <>
      <Sign of={show.severity} icon={show.icon} scope={scope} />
      {all > 1 && <span>{all}</span>}
    </>
  );

  // An alert first, then an agent that waits, then the island's own rules. An alert that is only a mark by now stands beside the others.
  const made = (): ReactElement<Shown> | undefined => {
    if (isAlert && !isMark)
      return (
        <Pill {...around} mode="alert" state={show.severity} what={`${what} ${ask !== undefined}`}>
          <Sign key={`sign ${show.id}`} of={show.severity} icon={show.icon} scope={scope} />
          {/* A touch says that somebody has seen it. The same key for the next one: a finger can be on it. */}
          <button type="button" className="says" dir="auto" {...seen}>
            <span className="words-in" key={show.id}>
              {/* It was said when it came: another number isn't read out again. */}
              <span aria-live="off">{words}</span>
            </span>
          </button>
          {spec.group && show.count !== undefined && <span className="count">×{show.count}</span>}
          {all > 1 && <span className="more">{all - 1} more</span>}
          {/* It can run out while the alert is there. */}
          {ask && (
            <button type="button" className="mark" key="asks" aria-label={ask.says} ref={ask.ref}>
              <span className="serious" data-role="warning">
                <Icon name="chat" scope={scope} />
              </span>
            </button>
          )}
        </Pill>
      );
    if (ask)
      return (
        <Pill {...around} mode="ask" what={`${ask.says} ${inMark ? what : ""}`}>
          <span className="serious" data-role="warning" key="ask">
            <Icon name="chat" scope={scope} />
          </span>
          <button type="button" className="says" dir="auto" ref={ask.ref}>
            {ask.says}
          </button>
          {inMark && (
            <button
              type="button"
              className="mark"
              key="mark"
              aria-label={`${wordOf(show.severity)}: ${words}`}
              ref={ofMark}
            >
              {inMark}
            </button>
          )}
        </Pill>
      );
    if (isAway || (!show && spec.idle === "hidden")) return undefined;
    if (!show || isAlert)
      return (
        <Pill {...around} mode="idle" state={show?.severity} what={what} touch={inMark ? ofMark : undefined}>
          {inMark && typeof spec.idle === "string" ? undefined : <Idle spec={spec} scope={scope} />}
          {inMark && (
            <span className="mark" key="mark">
              {inMark}
            </span>
          )}
        </Pill>
      );
    const room = `${size.thick} ${size.px} ${size.wide} ${outfit?.id} ${font} ${spec.weight}`;
    const said = (
      <span className="about" key={show.id}>
        {rule?.icon !== undefined && <Mark icon={rule.icon} name="" scope={scope} />}
        <Said what={what ?? ""} room={room} isSide={size.edge === "left" || size.edge === "right"}>
          {words}
        </Said>
      </span>
    );
    if (isOpen && rule?.open)
      return (
        <Pill {...around} mode="open" what={what} touch={ofRule}>
          <Guard key={`open ${show.id}`} instead={said}>
            <Open
              spec={rule.open}
              scope={scope}
              fitter={reads.shared.fitter}
              width={(size.open.width - OPEN_PAD * 2) * size.px}
              height={(size.open.height - OPEN_PAD * 2) * size.px}
            />
          </Guard>
        </Pill>
      );
    return (
      <Pill {...around} mode="rule" what={what} touch={ofRule}>
        {time}
        {said}
      </Pill>
    );
  };
  const now = made();
  const { going } = useGoing(now, motion === "none");
  if (now) return now;
  return going ? <Pill {...around} {...going.props} isGoing /> : null;
}

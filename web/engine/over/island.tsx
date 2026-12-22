// The island: a small sign on an edge of the page, with what the server says there is, and with the time or a few values until there is.
import { type CSSProperties, memo } from "react";
import type { AnyIcon, IslandValue, Island as Spec, WireIslandShow } from "../../formats/types";
import { useTouched } from "../actions/use";
import { islandSize } from "../grid/place";
import { Mark } from "../icons/mark";
import type { Read, Scope } from "../scope";
import { format, joined } from "../values/format";
import type { Look } from "../values/readers";
import { mark, say } from "../write";
import { useAsk } from "./panels";
import { type Reads, useOwnScope } from "./scope";
import { useSeen } from "./seen";
import { wordsOf } from "./words";

/** A text that follows what it reads. Undefined: there is nothing to say, and no room for it. */
const Bit = memo(function Bit({ read, scope }: { read: Read<string | undefined>; scope: Scope }) {
  const start = (node: HTMLSpanElement) => (look: Look) => {
    const now = read(look);
    mark(node, "data-empty", now === undefined ? "" : undefined);
    say(node, now ?? "");
  };
  return <span className="bit" ref={scope.write(start)} />;
});

type Way = Pick<Spec, "seconds" | "clock">;
const TIME = { type: "time" };

/** What a word of `idle` shows. */
function readOf(what: "time" | "date" | "next", scope: Scope, { seconds, clock }: Way): Read<string | undefined> {
  const units = { ...scope.units, clock: clock ?? scope.units.clock };
  const at = (now: number, as: "seconds" | "clock" | "day" | "date") =>
    format(now, { ...TIME, format: as }, units, now)[0];
  if (what === "time") return (look) => at(look.now(), (seconds ?? scope.units.seconds) ? "seconds" : "clock");
  if (what === "date") return (look) => `${at(look.now(), "day")} ${at(look.now(), "date")}`;
  const [name, until] = [scope.text("{calendar.next}"), scope.text("{calendar.next.at:until}")];
  return (look) => {
    const [next, left] = [name(look), until(look)];
    return next.known > 0 ? `${next.text}${left.known > 0 ? ` · ${left.text}` : ""}` : undefined;
  };
}

const Value = memo(function Value({ of, scope }: { of: IslandValue; scope: Scope }) {
  const { value, label, icon, levels } = of;
  const start = (node: HTMLElement) => {
    const [read, name] = [scope.value(value, { levels }), scope.text(label ?? scope.label(value))];
    const [before, text] = [node.querySelector(".label") as Element, node.querySelector(".now") as Element];
    return (look: Look) => {
      const now = read(look);
      say(before, icon ? "" : name(look).text);
      say(text, joined([now.text, now.unit]));
      mark(text, "data-role", now.state === "warning" || now.state === "danger" ? now.state : undefined);
      mark(node, "data-old", now.isOld ? "" : undefined);
    };
  };
  return (
    <span className="bit" ref={scope.write(start)}>
      {icon && <Mark icon={icon} name={label ?? value} scope={scope} />}
      <span className="label" />
      <span className="now" />
    </span>
  );
});

const Idle = memo(function Idle({ spec, scope }: { spec: Spec; scope: Scope }) {
  const { idle = ["time"], values = [] } = spec;
  if (typeof idle === "string") return <span className="line" />;
  return idle.map((what) =>
    what === "values" ? (
      values.map((one) => <Value key={one.value} of={one} scope={scope} />)
    ) : (
      <Bit key={what} read={readOf(what, scope, spec)} scope={scope} />
    ),
  );
});

const NOTHING = {};

interface Given extends Reads {
  spec: Spec;
  show?: WireIslandShow;
  /** How large a px of the screen is here. */
  px: number;
  /** The page has none, or somebody has hidden it: it is only there for an agent that waits. */
  isAway?: boolean;
}

export function Island({ spec, show: told, px, isAway, ...reads }: Given) {
  const scope = useOwnScope("island", reads);
  const [show, seen] = useSeen(told, scope.source);
  const { edge, thick, offset } = islandSize(spec);
  const isAlert = show?.from === "alert";
  const rule = isAlert ? undefined : spec.rules?.find(({ id }) => id === show?.id);
  const touched = useTouched(rule ?? NOTHING, scope);
  const ask = useAsk(scope);
  // An alert first, then an agent that waits, then the island's own rules.
  if (ask && !isAlert)
    return (
      <div
        className="island"
        data-part="island"
        data-edge={edge}
        data-shape={spec.shape ?? "pill"}
        data-says=""
        data-asks=""
        style={{ "--thick": `${thick * px}px`, "--away": `${offset * px}px` } as CSSProperties}
      >
        <i className="dot" data-role="warning" />
        <button type="button" className="says" ref={ask.ref}>
          {ask.says}
        </button>
      </div>
    );
  if (isAway || (!show && spec.idle === "hidden")) return null;
  const icon: AnyIcon | undefined = rule?.icon;
  const words = show && wordsOf(show.text, reads.known, reads.units, scope.source.clock.now());
  return (
    <div
      className="island"
      data-part="island"
      data-edge={edge}
      data-shape={spec.shape ?? "pill"}
      data-says={show ? "" : undefined}
      data-asks={isAlert ? "" : undefined}
      data-touch={touched ? "" : undefined}
      ref={touched?.ref}
      data-state={show?.severity}
      role={isAlert ? "alert" : touched?.props.role}
      tabIndex={touched?.props.tabIndex}
      style={{ "--thick": `${thick * px}px`, "--away": `${offset * px}px` } as CSSProperties}
    >
      {!show && <Idle spec={spec} scope={scope} />}
      {show?.severity && <i className="dot" data-role={show.severity} />}
      {icon !== undefined && <Mark icon={icon} name="" scope={scope} />}
      {show && !isAlert && <span className="says">{words}</span>}
      {/* A touch says that somebody has seen it. */}
      {isAlert && (
        <button type="button" className="says" {...seen}>
          {words}
        </button>
      )}
    </div>
  );
}

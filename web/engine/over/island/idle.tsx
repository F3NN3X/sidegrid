// What the island says while nothing happens: the time, the date, the next appointment and a few values, side by side or in turn.
import { memo, type ReactNode } from "react";
import type { IslandValue, Island as Spec } from "../../../formats/types";
import { Mark } from "../../icons/mark";
import type { Read, Scope } from "../../scope";
import { format, joined } from "../../values/format";
import type { Look } from "../../values/readers";
import { mark, say } from "../../write";
import { Sign } from "./sign";

/** A text that follows what it reads. Undefined: there is nothing to say, and no room for it. */
const Bit = memo(function Bit({ read, scope }: { read: Read<string | undefined>; scope: Scope }) {
  const start = (node: HTMLSpanElement) => (look: Look) => {
    const now = read(look);
    mark(node, "data-empty", now === undefined ? "" : undefined);
    say(node, now ?? "");
  };
  return <span className="bit" ref={scope.write(start)} />;
});

const TIME = { type: "time" };
type Word = "time" | "date" | "next";

/** What a word of `idle` shows. */
function readOf(what: Word, scope: Scope, { showSeconds, clock }: Spec): Read<string | undefined> {
  const units = { ...scope.units, clock: clock ?? scope.units.clock };
  const at = (now: number, as: "seconds" | "clock" | "day" | "date") =>
    format(now, { ...TIME, format: as }, units, now)[0];
  if (what === "time") return (look) => at(look.now(), (showSeconds ?? scope.units.showSeconds) ? "seconds" : "clock");
  if (what === "date") return (look) => `${at(look.now(), "day")} ${at(look.now(), "date")}`;
  const [name, until] = [scope.text("{calendar.next}"), scope.text("{calendar.next.at:until}")];
  return (look) => {
    const [next, left] = [name(look), until(look)];
    return next.known > 0 ? `${next.text}${left.known > 0 ? ` · ${left.text}` : ""}` : undefined;
  };
}

/** Drawn again only when the island was changed, and not with everything that it says. */
const Told = memo(function Told({ what, spec, scope }: { what: Word; spec: Spec; scope: Scope }) {
  return <Bit read={readOf(what, scope, spec)} scope={scope} />;
});

/** One that is too high or too low has its colour, and a sign: a colour alone says nothing to some. */
const Value = memo(function Value({ of, scope }: { of: IslandValue; scope: Scope }) {
  const { value, label, icon, levels } = of;
  const start = (node: HTMLElement) => {
    const [read, name] = [scope.value(value, { levels }), scope.text(label ?? scope.label(value))];
    const [before, text] = [node.querySelector(".label") as Element, node.querySelector(".now") as Element];
    return (look: Look) => {
      const now = read(look);
      say(before, icon ? "" : name(look).text);
      say(text, joined([now.text, now.unit]));
      mark(node, "data-role", now.state === "warning" || now.state === "danger" ? now.state : undefined);
      mark(node, "data-old", now.isOld ? "" : undefined);
    };
  };
  return (
    <span className="bit value-of" ref={scope.write(start)}>
      {icon && <Mark icon={icon} name={label ?? value} scope={scope} />}
      <span className="label" />
      <Sign scope={scope} />
      <span className="now" />
    </span>
  );
});

/** One after the other, in the room of the widest. What has nothing to say is left out. By the clock, so all displays show the same. */
function Turns({ seconds, scope, children }: { seconds: number; scope: Scope; children: ReactNode }) {
  const start = (node: HTMLElement) => (look: Look) => {
    const all = [...node.children].filter((one) => !one.matches("[data-empty]"));
    const at = Math.floor(look.now() / (seconds * 1000)) % all.length;
    for (const [i, one] of all.entries()) mark(one, "data-away", i === at ? undefined : "");
  };
  return (
    <span className="turns" ref={scope.write(start)}>
      {children}
    </span>
  );
}

/** Whether it shows the time while nothing happens: then that also stands beside what happens. */
export const hasTime = ({ idle = ["time"] }: Spec) => typeof idle !== "string" && idle.some((one) => one === "time");

export const Time = ({ spec, scope }: { spec: Spec; scope: Scope }) => <Told what="time" spec={spec} scope={scope} />;

/** With a turn the time stays, and the others take turns beside it. */
export const Idle = memo(function Idle({ spec, scope }: { spec: Spec; scope: Scope }) {
  const { idle = ["time"], values = [], every: turn = 0 } = spec;
  if (idle === "line") return <span className="line" />;
  if (idle === "hidden") return null;
  const isTurning = turn > 0;
  const all = idle
    .filter((what) => !(isTurning && what === "time"))
    .flatMap((what) =>
      what === "values"
        ? values.map((one) => <Value key={one.value} of={one} scope={scope} />)
        : [<Told key={what} what={what} spec={spec} scope={scope} />],
    );
  if (!isTurning) return all;
  return (
    <>
      {hasTime(spec) && <Time spec={spec} scope={scope} />}
      {all.length > 0 && (
        <Turns seconds={turn} scope={scope}>
          {all}
        </Turns>
      )}
    </>
  );
});

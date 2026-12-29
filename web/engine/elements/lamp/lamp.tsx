import { useMemo } from "react";
import type { Lamp, StateWord } from "../../../formats/types";
import { setRound } from "../../frames";
import type { Scope, Shown } from "../../scope";
import { within } from "../../theme/paint";
import type { Look } from "../../values/readers";
import { roleOf } from "../../values/reading";
import { mark, say } from "../../write";
import { common, isLoud, lettersOf } from "../common";
import { Drawn } from "../drawn";
import { shows } from "../image/image";

/** The one word the lamp shows: what the widget says it means, what its value means, or whether it is on. */
function wordOf(now: Shown, given: string[]): string {
  const said = given.find(isLoud) ?? given[0];
  if (said) return said;
  if (now.state && now.state !== "normal") return now.state;
  return now.value ? "on" : "off";
}

/** A light for a state: a dot, or the theme's drawing of one. */
export function LampElement({ spec, scope }: { spec: Lamp; scope: Scope }) {
  const start = (node: HTMLSpanElement) => {
    const drawn = new Drawn(node);
    const [read, readState] = [scope.value(spec.lamp), scope.states(spec.state)];
    return (look: Look) => {
      const [now, given, outfit] = [read(look), readState(look), scope.worn(look)];
      const word = wordOf(now, given);
      mark(node, "data-state", word);
      mark(node, "data-old", now.isOld ? "" : undefined);
      mark(node, "aria-label", now.text);
      scope.means(node, word);
      drawn.wear(outfit?.kit.own("lamp"));
      // A drawing has no picture of its own for what is only said, and shows the way something went in the colours of ok and danger.
      drawn.show(1, word === "info" || word === "current" ? "on" : roleOf(word as StateWord));
      const { pulse = [], seconds = 1.8 } = outfit?.whole.elements.lamp ?? {};
      const round = within(seconds, 1, 10) ?? 1.8;
      // All that pulse are at the same place of a round, whenever they began.
      if (mark(node, "data-pulses", (pulse as string[]).includes(word) ? String(round) : undefined)) {
        const now = Number(document.timeline.currentTime ?? 0) / 1000;
        setRound(node, `${round}s`);
        node.style.setProperty("--begun", `${-(now % round).toFixed(3)}s`);
      }
    };
  };
  const { size, letters, picture } = spec;
  const lamp = { className: "lamp", "data-part": "lamp", role: "img", ref: scope.write(start) };
  if (letters === undefined) return <span {...lamp} {...common(spec)} data-size={size ?? "S"} />;
  return (
    <span className="initials" {...common(spec)} data-size={size ?? "M"}>
      <span className="name-of" data-part="avatar">
        {picture !== undefined && <Picture of={picture} scope={scope} />}
        <Letters of={letters} scope={scope} />
      </span>
      <span {...lamp} />
    </span>
  );
}

/** Over the letters, which are seen until it is there. */
function Picture({ of, scope }: { of: string; scope: Scope }) {
  const ref = useMemo(
    () => (node: HTMLImageElement | null) => {
      if (!node) return undefined;
      const read = scope.raw(of);
      const shown = shows(node, scope.source, (isThere) => mark(node, "data-there", isThere ? "" : undefined));
      const stop = scope.add((look: Look) => {
        const { value } = read(look);
        const wanted = typeof value === "string" && value !== "" ? value : undefined;
        shown.show(wanted);
        mark(node, "data-wanted", wanted);
      });
      return () => {
        stop();
        shown.end();
      };
    },
    [of, scope],
  );
  return <img alt="" draggable={false} ref={ref} />;
}

/** For a name that is empty. */
const NOBODY = "?";
function Letters({ of, scope }: { of: string; scope: Scope }) {
  const start = (node: HTMLElement) => {
    const read = scope.text(of);
    return (look: Look) => say(node, lettersOf(read(look).text) || NOBODY);
  };
  return <span aria-hidden="true" ref={scope.write(start)} />;
}

import type { CSSProperties } from "react";
import type { Bar } from "../../../formats/types";
import { both } from "../../actions/use";
import type { Scope, Shown } from "../../scope";
import type { Look } from "../../values/readers";
import { mark, states } from "../../write";
import { common, isLoud, lastWord } from "../common";
import { dragged } from "../dragged";
import { Cells } from "./cells";

function update(node: HTMLElement, fills: Iterable<Element>, now: Shown, given: string[]) {
  mark(node, "data-role", given.find((word) => word !== "current") ?? now.role);
  mark(node, "data-old", now.isOld ? "" : undefined);
  for (const fill of fills) mark(fill, "data-state", states(now.state, ...given));
  // Moved and not resized: nothing has to be laid out again.
  node.style.setProperty("--share", now.share.toFixed(4));
}

export function BarElement({ spec, scope }: { spec: Bar; scope: Scope }) {
  const { blocks, do: command } = spec;
  let moved: ReturnType<typeof dragged> | undefined;
  const start = (node: HTMLDivElement) => {
    const fills = node.querySelectorAll('[data-part="bar-fill"]');
    const given = command && { name: spec.bar, command, with: spec.with, isUpright: spec.upright === true };
    moved = given ? dragged(node, given, scope) : undefined;
    const own = moved;
    const [read, readState] = [scope.value(spec.bar, spec, own?.mine), scope.states(spec.state)];
    const name = own && scope.text(scope.names.info(spec.bar).label ?? lastWord(spec.bar));
    let cells: Cells | undefined;
    return (look: Look) => {
      const [now, given, drawing] = [read(look), readState(look), scope.worn(look)?.kit.bar()];
      own?.show(now, look, name);
      update(node, fills, now, given);
      if (drawing) cells ??= new Cells(node, spec.upright === true, blocks);
      cells?.wear(drawing);
      cells?.show(now.share, [given.find(isLoud) ?? now.state].filter(Boolean));
      scope.means(node, now.state, ...given);
    };
  };
  const ends = () => () => {
    moved?.end();
    moved = undefined;
  };
  return (
    <div
      className="bar"
      data-dragging={command ? "" : undefined}
      data-part={blocks ? undefined : "bar"}
      data-blocks={blocks ? "" : undefined}
      {...common(spec)}
      data-size={spec.size ?? "M"}
      data-upright={spec.upright ? "" : undefined}
      ref={both(scope.write(start), command ? ends : undefined)}
    >
      {blocks ? (
        // Each is a small bar as the theme draws one, with its own part of what the whole is filled.
        Array.from({ length: blocks }, (_, i) => (
          // biome-ignore lint/suspicious/noArrayIndexKey: a block is only its place.
          <div key={i} data-part="bar" style={{ "--own": `calc(var(--share, 0) * ${blocks} - ${i})` } as CSSProperties}>
            <div data-part="bar-fill" />
          </div>
        ))
      ) : (
        <div data-part="bar-fill" />
      )}
      {command && <input type="range" aria-orientation={spec.upright ? "vertical" : "horizontal"} />}
      {command && <i className="focus" />}
    </div>
  );
}

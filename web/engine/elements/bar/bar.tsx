import type { CSSProperties } from "react";
import type { Bar } from "../../../formats/types";
import type { Scope, Shown } from "../../scope";
import type { Look } from "../../values/readers";
import { mark, states } from "../../write";
import { common, isLoud } from "../common";
import { Cells } from "./cells";

function update(node: HTMLElement, fills: Iterable<Element>, now: Shown, given: string[]) {
  mark(node, "data-role", given.find((word) => word !== "current") ?? now.role);
  mark(node, "data-old", now.isOld ? "" : undefined);
  for (const fill of fills) mark(fill, "data-state", states(now.state, ...given));
  // Moved and not resized: nothing has to be laid out again.
  node.style.setProperty("--share", now.share.toFixed(4));
}

export function BarElement({ spec, scope }: { spec: Bar; scope: Scope }) {
  const { blocks } = spec;
  const start = (node: HTMLDivElement) => {
    const fills = node.querySelectorAll('[data-part="bar-fill"]');
    const [read, readState] = [scope.value(spec.bar, spec), scope.states(spec.state)];
    let cells: Cells | undefined;
    return (look: Look) => {
      const [now, given, drawing] = [read(look), readState(look), scope.worn(look)?.kit.bar()];
      update(node, fills, now, given);
      if (drawing) cells ??= new Cells(node, spec.upright === true, blocks);
      cells?.wear(drawing);
      cells?.show(now.share, [given.find(isLoud) ?? now.state].filter(Boolean));
      scope.means(node, now.state, ...given);
    };
  };
  return (
    <div
      className="bar"
      data-part={blocks ? undefined : "bar"}
      data-blocks={blocks ? "" : undefined}
      {...common(spec)}
      data-size={spec.size ?? "M"}
      data-upright={spec.upright ? "" : undefined}
      ref={scope.write(start)}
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
    </div>
  );
}

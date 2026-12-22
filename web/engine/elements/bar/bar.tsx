import type { Bar } from "../../../formats/types";
import type { Scope, Shown } from "../../scope";
import type { Look } from "../../values/readers";
import { mark, states } from "../../write";
import { common, isLoud } from "../common";
import { Cells } from "./cells";

function update(node: HTMLElement, fill: HTMLElement, now: Shown, given: string[]) {
  mark(node, "data-role", given.find((word) => word !== "current") ?? now.role);
  mark(node, "data-old", now.isOld ? "" : undefined);
  mark(fill, "data-state", states(now.state, ...given));
  // Moved and not resized: nothing has to be laid out again.
  fill.style.setProperty("--share", now.share.toFixed(4));
}

export function BarElement({ spec, scope }: { spec: Bar; scope: Scope }) {
  const start = (node: HTMLDivElement) => {
    const fill = node.firstElementChild as HTMLElement;
    const [read, readState] = [scope.value(spec.bar, spec), scope.states(spec.state)];
    let cells: Cells | undefined;
    return (look: Look) => {
      const [now, given, drawing] = [read(look), readState(look), scope.worn(look)?.kit.bar()];
      update(node, fill, now, given);
      if (drawing) cells ??= new Cells(node, spec.upright === true);
      cells?.wear(drawing);
      cells?.show(now.share, [given.find(isLoud) ?? now.state].filter(Boolean));
      scope.means(node, now.state, ...given);
    };
  };
  return (
    <div
      className="bar"
      data-part="bar"
      {...common(spec)}
      data-size={spec.size ?? "M"}
      data-upright={spec.upright ? "" : undefined}
      ref={scope.write(start)}
    >
      <div data-part="bar-fill" />
    </div>
  );
}

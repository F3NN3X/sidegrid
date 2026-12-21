import type { Meter } from "../../../formats/types";
import type { Scope } from "../../scope";
import type { Look } from "../../values/readers";
import { mark } from "../../write";
import { common } from "../common";

/** How loud each side is, from 0 to 1. A meter with one number has the same on both. */
function sides(value: unknown): [left: number, right: number] {
  const { left, right } =
    value !== null && typeof value === "object" ? (value as Record<string, unknown>) : { left: value };
  const loud = (one: unknown) => (typeof one === "number" ? Math.min(Math.max(one / 100, 0), 1) : 0);
  return [loud(left), loud(right ?? left)];
}

/** Two bars that move up to 20 times a second. They are only moved: the page is not laid out for it, and React has no part in it. */
export function MeterElement({ spec, scope }: { spec: Meter; scope: Scope }) {
  const start = (node: HTMLDivElement) => {
    const fills = [...node.children].map((side) => side.firstElementChild as HTMLElement);
    const read = scope.raw(spec.meter);
    return (look: Look) => {
      const { value, isOld } = read(look);
      sides(value).forEach((loud, i) => {
        const off = `${((loud - 1) * 100).toFixed(1)}%`;
        fills[i].style.setProperty(
          "transform",
          spec.upright ? `translateY(${off.replace("-", "")})` : `translateX(${off})`,
        );
      });
      mark(node, "data-old", isOld ? "" : undefined);
    };
  };
  const side = () => (
    <div data-part="bar">
      <div data-part="bar-fill" />
    </div>
  );
  return (
    <div className="meter" {...common(spec)} data-upright={spec.upright ? "" : undefined} ref={scope.write(start)}>
      {side()}
      {side()}
    </div>
  );
}

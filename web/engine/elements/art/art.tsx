import type { Art } from "../../../formats/types";
import type { Scope } from "../../scope";
import type { Look } from "../../values/readers";
import { mark } from "../../write";
import { common } from "../common";
import { Drawn } from "../drawn";

/** The theme's picture of the weather. A kind there is none of leaves its place empty. */
export function ArtElement({ spec, scope }: { spec: Art; scope: Scope }) {
  const start = (node: HTMLSpanElement) => {
    const [read, drawn] = [scope.raw(spec.art), new Drawn(node)];
    return (look: Look) => {
      const { value, isOld } = read(look);
      drawn.wear(typeof value === "string" ? scope.worn(look)?.kit.art(value) : undefined);
      drawn.show(1, "normal");
      mark(node, "data-old", isOld ? "" : undefined);
    };
  };
  return (
    <span className="art" data-part="art" {...common(spec)} data-size={spec.size ?? "M"} ref={scope.write(start)} />
  );
}

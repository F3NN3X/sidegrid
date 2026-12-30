import type { Share } from "../../../formats/types";
import type { Scope } from "../../scope";
import type { Look } from "../../values/readers";
import { mark } from "../../write";
import { common } from "../common";

/** The most parts that are drawn: more would be thinner than a px. */
const MOST = 100;
/** How many colours for lines there are: after the last comes the first again, as for swatch. */
export const SERIES = 6;

/** How a whole is shared out: one bar, a part for each item in its colour. */
export function ShareElement({ spec, scope }: { spec: Share; scope: Scope }) {
  const start = (node: HTMLDivElement) => {
    const [read, readList] = [scope.field(spec.share, spec.of), scope.raw(spec.share)];
    return (look: Look) => {
      mark(node, "data-old", readList(look).isOld ? "" : undefined);
      const all = read(look).slice(0, MOST);
      while (node.children.length > all.length) node.lastElementChild?.remove();
      while (node.children.length < all.length) node.append(document.createElement("i"));
      const muches = all.map(({ value }) => (typeof value === "number" && value > 0 ? value : 0));
      // Against the largest: parts that come to less than 1 together would leave a piece of the bar empty.
      const most = Math.max(...muches, 0);
      muches.forEach((own, i) => {
        const part = node.children[i] as HTMLElement;
        const much = own > 0 ? own / most : 0;
        part.hidden = much === 0;
        part.style.setProperty("flex-grow", String(much));
        part.style.setProperty("background", `var(--own-series-${(i % SERIES) + 1})`);
      });
    };
  };
  return (
    <div
      className="share"
      data-part="bar"
      aria-hidden="true"
      {...common(spec)}
      data-size={spec.size ?? "M"}
      ref={scope.write(start)}
    />
  );
}

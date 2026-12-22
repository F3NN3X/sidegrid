import icons from "virtual:icons";
import type { Scope } from "../scope";
import { copyOf, type Drawing } from "../theme/drawing";
import { mark } from "../write";

function shape([tag, attributes]: [string, Record<string, string>]): Element {
  const node = document.createElementNS("http://www.w3.org/2000/svg", tag);
  for (const [name, value] of Object.entries(attributes)) node.setAttribute(name, value);
  return node;
}

/** An icon by its name, or by the value in "{…}". A name there is no icon for leaves its place empty. */
export function Icon({ name, scope }: { name: string; scope: Scope }) {
  const start = (node: SVGSVGElement) => {
    const read = scope.text(name);
    let drawn: Drawing | undefined;
    return (look: Parameters<typeof read>[0]) => {
      const now = read(look).text;
      // A theme can have its own for any of them.
      const own = scope.worn(look)?.kit.icon(now);
      const isOther = mark(node, "data-icon", now);
      if (!isOther && own === drawn) return;
      drawn = own;
      if (own) node.replaceChildren(...copyOf(own).childNodes);
      else node.replaceChildren(...(Object.hasOwn(icons, now) ? icons[now] : []).map(shape));
      node.setAttribute("viewBox", own ? `0 0 ${own.width} ${own.height}` : "0 0 24 24");
    };
  };
  return <svg data-part="icon" viewBox="0 0 24 24" aria-hidden="true" ref={scope.write(start)} />;
}

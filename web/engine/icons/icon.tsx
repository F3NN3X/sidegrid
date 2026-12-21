import icons from "virtual:icons";
import type { Scope } from "../scope";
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
    return (look: Parameters<typeof read>[0]) => {
      const now = read(look).text;
      if (mark(node, "data-icon", now))
        node.replaceChildren(...(Object.hasOwn(icons, now) ? icons[now] : []).map(shape));
    };
  };
  return <svg data-part="icon" viewBox="0 0 24 24" aria-hidden="true" ref={scope.write(start)} />;
}

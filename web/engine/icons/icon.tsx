import icons from "virtual:icons";
import type { Scope } from "../scope";
import { copyOf, type Drawing } from "../theme/drawing";
import { mark } from "../write";

function shape([tag, attributes]: [string, Record<string, string>]): Element {
  const node = document.createElementNS("http://www.w3.org/2000/svg", tag);
  for (const [name, value] of Object.entries(attributes)) node.setAttribute(name, value);
  return node;
}

type Shape = [string, Record<string, string>];
/** Whether it ends where it begins. */
function isClosed([tag, { d = "" }]: Shape): boolean {
  const start = /^M([\d.]+) ([\d.]+)/.exec(d);
  return tag === "path" ? /z$/i.test(d) || (start !== null && d.endsWith(` ${start[1]} ${start[2]}`)) : tag !== "line";
}

let last = 0;
/** One of our own as a whole shape: what is closed in it is filled, and the lines that lie on that are left open. */
function solid(shapes: Shape[]): Element[] {
  const [closed, lines] = [shapes.filter(isClosed), shapes.filter((one) => !isClosed(one))];
  if (closed.length === 0) return shapes.map(shape);
  const put = (tag: string, attributes: Record<string, string>, ...inside: Element[]) => {
    const node = shape([tag, attributes]);
    node.append(...inside);
    return node;
  };
  const [clip, mask] = [`whole${++last}`, `open${last}`];
  const all = { x: "-2", y: "-2", width: "28", height: "28" };
  const open = { "clip-path": `url(#${clip})`, stroke: "black", "stroke-width": "1.6" };
  return [
    put("clipPath", { id: clip }, ...closed.map(shape)),
    put(
      "mask",
      { id: mask, maskUnits: "userSpaceOnUse", ...all },
      shape(["rect", { ...all, fill: "white", stroke: "none" }]),
      put("g", open, ...lines.map(shape)),
    ),
    put("g", { mask: `url(#${mask})` }, ...lines.map(shape), put("g", { fill: "currentColor" }, ...closed.map(shape))),
  ];
}

/** Where what is drawn begins and ends, from the top, as shares of its height: an icon has some room about it. */
function reach(node: SVGSVGElement, height: number) {
  const box = node.getBBox();
  // One that isn't laid out has no size: it is measured when it gets one.
  if (box.height === 0 && node.childElementCount > 0 && node.clientHeight === 0) {
    const seen = new ResizeObserver(() => {
      if (node.clientHeight === 0) return;
      seen.disconnect();
      reach(node, height);
    });
    seen.observe(node);
  }
  // Half of its line lies outside of a shape.
  const [from, to] = box.height > 0 ? [box.y - 1, box.y + box.height + 1] : [0, height];
  node.style.setProperty("--from", (Math.max(from, 0) / height).toFixed(3));
  node.style.setProperty("--to", (Math.min(to, height) / height).toFixed(3));
}

/** What the drawing says of all of it goes on a group, since the node is ours. How thick its lines are is what the theme says of all icons. */
function whole(own: Drawing): Element {
  const { childNodes, attributes } = copyOf(own);
  const group = shape(["g", {}]);
  for (const { name, value } of attributes)
    if (/^(fill|stroke(?!-width)|opacity)/.test(name)) group.setAttribute(name, value);
  group.append(...childNodes);
  // Our own icons are lines, and get theirs from the sheet. What only says how it is filled is no line, and would lose its small holes.
  for (const one of group.querySelectorAll("path, rect, circle, ellipse, line, polyline, polygon")) {
    const fill = one.closest("[fill]")?.getAttribute("fill") ?? "none";
    if (fill !== "none" && !one.closest("[stroke]")) one.setAttribute("stroke", "none");
  }
  return group;
}

/** Puts an icon into its node: the theme's own, or ours. A name there is no icon for leaves it empty. */
export function drawIcon(node: SVGSVGElement, name: string, own: Drawing | undefined, isWhole = false) {
  if (own) node.replaceChildren(whole(own));
  else {
    const shapes = Object.hasOwn(icons, name) ? icons[name] : [];
    node.replaceChildren(...(isWhole ? solid(shapes) : shapes.map(shape)));
  }
  node.setAttribute("viewBox", own ? `0 0 ${own.width} ${own.height}` : "0 0 24 24");
}

/**
 * An icon by its name, or by the value in "{…}". A name there is no icon for leaves its place empty. `isWhole`: as a filled shape, that
 * knows where it begins and ends.
 */
export function Icon({ name, scope, isWhole = false }: { name: string; scope: Scope; isWhole?: boolean }) {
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
      drawIcon(node, now, own, isWhole);
      if (isWhole) reach(node, own?.height ?? 24);
    };
  };
  return <svg data-part="icon" viewBox="0 0 24 24" aria-hidden="true" ref={scope.write(start)} />;
}

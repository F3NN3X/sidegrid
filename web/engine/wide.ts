// How wide and high something is, told by the browser. Asked for while it is written, it would have the page laid out.
type Size = Pick<DOMRectReadOnly, "width" | "height">;

const NONE: Size = { width: 0, height: 0 };
const sizes = new WeakMap<Element, Size>();
let looks: ResizeObserver | undefined;

/** In px. Nothing until the browser has said it. */
export function sizeOf(node: Element): Size {
  const size = sizes.get(node);
  if (size) return size;
  sizes.set(node, NONE);
  looks ??= new ResizeObserver((all) => {
    for (const { target, contentRect } of all) sizes.set(target, contentRect);
  });
  looks.observe(node);
  return NONE;
}

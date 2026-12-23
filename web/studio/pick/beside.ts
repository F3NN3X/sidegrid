/** Of things that lie in lines, the one that an arrow key leads to. */
export function beside(all: HTMLElement[], from: HTMLElement, key: string): HTMLElement | undefined {
  const at = all.indexOf(from);
  if (key === "ArrowRight" || key === "ArrowLeft") return all[at + (key === "ArrowRight" ? 1 : -1)];
  const own = from.getBoundingClientRect();
  const isDown = key === "ArrowDown";
  const others = (isDown ? all.slice(at + 1) : all.slice(0, Math.max(at, 0)).reverse()).map((one) => ({
    one,
    box: one.getBoundingClientRect(),
  }));
  const next = others.find(({ box }) => (isDown ? box.top >= own.bottom : box.bottom <= own.top));
  if (!next) return undefined;
  const line = others.filter(({ box }) => Math.abs(box.bottom - next.box.bottom) < 4);
  const far = ({ left, right }: DOMRect) => Math.abs((left + right - own.left - own.right) / 2);
  return line.reduce((a, b) => (far(b.box) < far(a.box) ? b : a)).one;
}

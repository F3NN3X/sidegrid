/** Runs in each page before its own code: colours, what lies behind, and how light that is. */
export function colours() {
  // Colours as numbers, whatever they are written as.
  const brush = document.createElement("canvas").getContext("2d", { willReadFrequently: true });
  const known = new Map();
  const numbers = (color) => {
    if (!known.has(color)) {
      brush.clearRect(0, 0, 1, 1);
      brush.fillStyle = color;
      brush.fillRect(0, 0, 1, 1);
      const [r, g, b, a] = brush.getImageData(0, 0, 1, 1).data;
      known.set(color, [r, g, b, a / 255]);
    }
    return known.get(color);
  };
  const over = ([r, g, b, a], under) => [r, g, b].map((c, i) => c * a + under[i] * (1 - a));
  const behind = (e) => {
    const layers = [];
    for (let at = e; at; at = at.parentElement) {
      const color = numbers(getComputedStyle(at).backgroundColor);
      if (color[3] > 0) layers.push(color);
      if (color[3] === 1) break;
    }
    return layers.reduceRight((under, layer) => over(layer, under), [255, 255, 255]);
  };
  const light = (color) => {
    const [r, g, b] = color.map((c) => (c / 255 <= 0.04045 ? c / 255 / 12.92 : ((c / 255 + 0.055) / 1.055) ** 2.4));
    return 0.2126 * r + 0.7152 * g + 0.0722 * b;
  };
  window.looking = { numbers, over, behind, light };
}

/** Runs in the page: what is cut off, what sticks out, and text with too little contrast. Each once, as a line to read. */
export function findings() {
  const said = new Set();
  const nameOf = (e) => {
    const text = (e.textContent || e.getAttribute("aria-label") || e.value || "").trim().replace(/\s+/g, " ");
    return `${e.localName} “${text.slice(0, 40)}”`;
  };
  const isSeen = (e) => e.checkVisibility({ opacityProperty: true, visibilityProperty: true });

  const { numbers, over, behind, light } = window.looking;

  /** What is in a list that scrolls sideways can be brought into view. */
  const isScrolled = (e) => {
    for (let at = e.parentElement; at; at = at.parentElement)
      if (["auto", "scroll"].includes(getComputedStyle(at).overflowX) && at.scrollWidth > at.clientWidth) return true;
    return false;
  };

  for (const e of document.querySelectorAll("body *")) {
    if (e.closest("svg") || !isSeen(e)) continue;
    const box = e.getBoundingClientRect();
    if (box.width === 0 || box.height === 0) continue;
    const style = getComputedStyle(e);
    if (e.scrollWidth > e.clientWidth + 1 && e.clientWidth > 0 && style.display !== "inline") {
      if (["auto", "scroll"].includes(style.overflowX)) said.add(`scrolls sideways: ${nameOf(e)}`);
      else if (style.overflowX !== "visible") said.add(`cut off: ${nameOf(e)}`);
    }
    if ((box.right > innerWidth + 1 || box.left < -1) && !isScrolled(e)) said.add(`sticks out: ${nameOf(e)}`);
    const hasText = [...e.childNodes].some((node) => node.nodeType === Node.TEXT_NODE && node.data.trim());
    if (!hasText || e.closest(":disabled")) continue;
    const back = behind(e);
    const [a, b] = [light(over(numbers(style.color), back)), light(back)].sort((x, y) => y - x);
    const contrast = (a + 0.05) / (b + 0.05);
    if (contrast < 4.5) said.add(`hard to read, ${contrast.toFixed(1)}:1: ${nameOf(e)}`);
  }
  const all = [...said];
  return all.length > 8 ? [...all.slice(0, 8), `and ${all.length - 8} more`] : all;
}

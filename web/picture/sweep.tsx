// One widget at many sizes, and what of that is odd: it says "Too small" where a smaller card has room, something is cut, or a wider or
// higher card shows less. Nothing of it is kept as a picture.
import { createRoot } from "react-dom/client";
import { Stage } from "../engine/stage";
import type { ThemeChoice } from "../formats/types";
import { at, type Sweep } from "./given";
import { isSeen, isTooSmall, placed } from "./look";
import type { Made, ready } from "./main";
import { type Cell, type Odd, oddOf, type Shows, sizeOf } from "./odd";

/** So many are drawn at once: more of them take the browser no less time each. */
const AT_ONCE = 24;

type Size = Made["size"];
type Draw = (
  widget: string,
  size: Size,
  theme: ThemeChoice,
  settings: Record<string, unknown>,
) => Made & { layout?: string };

const KINDS =
  "text number gauge trend symbol bar lamp heat blocks rings clock compass sunpath timeline meter spectrum fader toggle button picture art swatch share range draw web video divider".split(
    " ",
  );
function showsOf(card: Element): Shows {
  const all: Shows = new Map();
  for (const kind of KINDS) {
    const seen = [...card.querySelectorAll(`.body .${kind}`)].filter((node) => {
      const isBlank = (kind === "text" || kind === "number") && !node.textContent?.trim();
      const { width, height } = node.getBoundingClientRect();
      return !isBlank && width > 0 && height > 0 && isSeen(node);
    });
    if (seen.length > 0) all.set(kind, seen.length);
  }
  return all;
}

export async function sweep(asked: Sweep, draw: Draw, isReady: typeof ready): Promise<{ cards: number; odd: Odd[] }> {
  const { widget, theme, presets, widths, heights, usual } = asked;
  const root = createRoot(document.getElementById("app") as HTMLElement);
  const sizes: Size[] = heights.flatMap((height) => widths.map((width) => ({ width, height })));
  const [width, height] = usual;
  if (!sizes.some((one) => one.width === width && one.height === height)) sizes.push({ width, height });
  const all = presets.flatMap(({ settings }, preset) => sizes.map((size) => ({ preset, size, settings })));
  const cells: Cell[][] = presets.map(() => []);
  for (let i = 0; i < all.length; i += AT_ONCE) {
    const part = all.slice(i, i + AT_ONCE);
    at(`${presets[part[0].preset].title} ${sizeOf(part[0].size)}`);
    const made = part.map(({ size, settings }) => draw(widget, size, theme, settings));
    root.render(
      <div key={i} className="sweep">
        {made.map(({ size, source, drawn, worn }, n) => (
          // biome-ignore lint/suspicious/noArrayIndexKey: they never change.
          <div key={n} style={size}>
            <Stage source={source} drawn={drawn} worn={worn} />
          </div>
        ))}
      </div>,
    );
    const [hosts] = await isReady(made);
    hosts.forEach((host, n) => {
      const card = host.shadowRoot?.querySelector(".card");
      if (!card) return;
      const { size, layout } = made[n];
      const isSmall = isTooSmall(card);
      const cut = isSmall ? [] : placed(card).map(({ what, of }) => `${what}: ${of}`);
      const shows: Shows = isSmall ? new Map() : showsOf(card);
      cells[part[n].preset].push({ ...size, layout, isTooSmall: isSmall, cut: [...new Set(cut)], shows });
    });
  }
  return { cards: all.length, odd: presets.flatMap(({ title }, i) => oddOf(title, cells[i], usual)) };
}

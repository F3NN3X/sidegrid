// The looks to begin with: how the island is drawn and nothing else, so what it shows and where it is stay. Pure.
import type { Island } from "../../../formats/types.ts";
import { FIRST, type OnIsland, setOne } from "./changes.ts";

/** What a look says something of. */
const KEYS = ["shape", "colors", "opacity", "line", "shadow", "weight"] as const;
type Look = Pick<Island, (typeof KEYS)[number]>;

export interface Named {
  id: string;
  title: string;
  look: Look;
}

const BLACK: Look = { colors: "black", line: "none", weight: 600 };
export const LOOKS: readonly Named[] = [
  { id: "theme", title: "As the theme", look: {} },
  { id: "classic", title: "Black pill", look: BLACK },
  { id: "notch", title: "Notch", look: { ...BLACK, shape: "notch", shadow: false } },
  { id: "glass", title: "Frosted", look: { ...BLACK, opacity: 65, line: "thin", weight: 500 } },
  {
    id: "cards",
    title: "Like the cards",
    look: { colors: { back: "card", text: "text" }, line: "thin", weight: 500 },
  },
  {
    id: "outline",
    title: "Glowing line",
    look: { colors: { back: "card", text: "text" }, line: "glow", shadow: false, weight: 700 },
  },
  {
    id: "light",
    title: "Light",
    look: { colors: { back: "#f4f4f1", text: "#1b1b1f" }, line: "thin", weight: 500 },
  },
];

export const setLook =
  (look: Look): OnIsland =>
  (island) =>
    KEYS.reduce((now, key) => setOne(key, look[key])(now) ?? now, island);

const written = (of: Look) => JSON.stringify(KEYS.map((key) => of[key] ?? (FIRST as Look)[key] ?? null));
/** The one it has. Undefined: one of its own. */
export const lookOf = (island: Island) => LOOKS.find(({ look }) => written(look) === written(island))?.id;

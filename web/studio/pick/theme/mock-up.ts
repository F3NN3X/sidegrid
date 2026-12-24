// What a theme is shown on where there are many: a gauge, bars, a graph and a clock, the same for all, so that they can be told apart and are
// drawn quickly.
import type { Screen, WireValue } from "../../../formats/types.ts";

/** Windows itself says it, so it is there with no program that reads sensors. */
const MEMORY = (style: string, name: string) => ({ settings: { value: "mem.load", style, name } });
const MOCK_UP: Screen = {
  format: 1,
  title: "Theme",
  size: { width: 640, height: 360 },
  grid: { columns: 2, rows: 5, gap: 10, pad: 10 },
  theme: "",
  pages: [
    {
      id: "one",
      title: "One",
      cards: [
        { id: "clock", widget: "sidegrid/clock", at: [0, 0, 1, 2] },
        { id: "memory", widget: "sidegrid/memory", at: [0, 2, 1, 3] },
        { id: "gauge", widget: "sidegrid/value", at: [1, 0, 1, 3], ...MEMORY("gauge", "Gauge") },
        { id: "graph", widget: "sidegrid/value", at: [1, 3, 1, 2], ...MEMORY("graph", "Graph") },
      ],
    },
  ],
};
/** The sources its widgets read. Values are made up only for these. */
const READS = ["mem", "now"];

export const mockUp = (theme: Screen["theme"]): Screen => ({ ...MOCK_UP, theme });
export const readBy = (known: readonly WireValue[]) => known.filter(({ id }) => READS.includes(id.split(".")[0]));

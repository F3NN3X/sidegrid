// A page with every element on it and every state, to see a theme on. Its widgets are only for this.
import type { Element, Screen, StateWord, ThemeChoice, Widget } from "../formats/types";

const STATES: StateWord[] = ["ok", "info", "warning", "danger", "on", "off", "current", "up", "down"];

type Several = [Element, ...Element[]];
/** Without a surface of its own: its text stands on the page. */
const BARE = "bare";
type At = [column: number, row: number, wide: number, high: number];
const VIEWS: Record<string, [At, Element]> = {
  states: [
    [0, 0, 5, 3],
    {
      col: [
        { heading: "States", icon: "bell", note: "all of them" },
        {
          row: STATES.map((state) => ({
            col: [
              { symbol: "bell", state },
              { lamp: "cpu.load", state },
            ],
            box: "tile",
            state,
            grow: 1,
            align: "center",
            justify: "center",
          })) as unknown as Several,
          gap: 6,
          grow: 1,
        },
        // In three rows: all of them beside each other have no room.
        ...[STATES.slice(0, 3), STATES.slice(3, 6), STATES.slice(6)].map((some) => ({
          row: some.map((state) => ({ text: state, style: "chip", state })) as unknown as Several,
          gap: 6,
          justify: "between",
        })),
      ],
      gap: 6,
    } as Element,
  ],
  texts: [
    [5, 0, 3, 3],
    {
      col: [
        { heading: "Texts", icon: "file" },
        { text: "A title", style: "title" },
        { text: "What is said, in a line of text" },
        { text: "A label", style: "label" },
        { divider: true },
        { stat: "mem.used", icon: "memory" },
      ],
      gap: 4,
    } as Element,
  ],
  numbers: [
    [8, 0, 2, 3],
    {
      col: [
        { number: "cpu.load", size: "XL", grow: 1 },
        { number: "cpu.temp" },
        { bar: "cpu.load" },
        { bar: "gpu.vram.load", blocks: 10 },
      ],
      gap: 6,
    } as Element,
  ],
  gauge: [[10, 0, 2, 3], { gauge: "cpu.load", label: "Load", grow: 1 } as Element],
  trend: [
    [0, 3, 4, 3],
    {
      col: [
        { heading: "Trend" },
        { trend: ["cpu.load", "gpu.load"], names: ["CPU", "GPU"], axis: true, minutes: 30, grow: 1 },
      ],
    } as Element,
  ],
  chart: [
    [4, 3, 4, 3],
    {
      col: [
        { heading: "Chart" },
        { chart: "weather.hours", at: "time", of: ["temp"], bars: "chance", axis: true, grow: 1 },
      ],
    } as Element,
  ],
  heat: [[8, 3, 2, 3], { heat: "cpu.cores", of: "load", grow: 1 } as Element],
  clock: [[10, 3, 2, 3], { clock: "now", showSeconds: true, grow: 1 } as Element],
  table: [
    [0, 6, 4, 3],
    {
      col: [
        { heading: "Table", icon: "disk" },
        {
          table: "drives",
          grow: 1,
          columns: [
            { head: "Name", cell: { text: "{item.name}" }, grow: 1 },
            { head: "Full", cell: { bar: "item.load", size: "S" }, grow: 1 },
            { head: "°C", cell: { number: "item.temp" }, align: "end" },
          ],
        },
      ],
    } as Element,
  ],
  share: [
    [4, 6, 2, 3],
    {
      col: [
        { share: "steam.recent", of: "two" },
        {
          repeat: "steam.recent",
          grow: 1,
          as: { row: [{ swatch: "n" }, { text: "{item.name}", grow: 1 }], gap: 6, align: "center" },
        },
      ],
      gap: 8,
    } as Element,
  ],
  sound: [
    [6, 6, 2, 3],
    {
      col: [
        { spectrum: "audio.spectrum", grow: 1 },
        { repeat: "wavelink.channels", limit: 2, overflow: "cut", as: { meter: "item.meter" } },
      ],
      gap: 8,
    } as Element,
  ],
  pictures: [
    [8, 6, 2, 3],
    {
      col: [
        { image: "media.cover", style: "cover", grow: 1 },
        { art: "weather.kind", grow: 1 },
      ],
      gap: 8,
    } as Element,
  ],
  rings: [[10, 6, 2, 3], { rings: ["cpu.load", "gpu.load", "mem.load"], grow: 1 } as Element],
  timeline: [
    [0, 9, 4, 3],
    {
      col: [
        { heading: "Timeline" },
        {
          timeline: "calendar.events",
          at: "start",
          to: "end",
          span: [-8, 4],
          as: { text: "{item.title}" },
          grow: 1,
        },
      ],
    } as Element,
  ],
  blocks: [
    [4, 9, 2, 3],
    {
      col: [
        { text: "Blocks", style: "label" },
        { blocks: "cpu.load", count: 20, grow: 1 },
      ],
      gap: 6,
    } as Element,
  ],
  range: [
    [6, 9, 2, 3],
    {
      repeat: "weather.days",
      grow: 1,
      as: {
        row: [
          { number: "item.low", bare: true },
          { range: ["item.low", "item.high"], within: ["n", "drives.hottest"], grow: 1 },
          { number: "item.high", bare: true },
        ],
        gap: 6,
        align: "center",
      },
    } as Element,
  ],
  toggle: [[8, 11, 2, 1], { toggle: "media.playing", label: "", do: "media.play" } as Element],
  touch: [
    [8, 9, 2, 2],
    {
      col: [
        { button: "Play", icon: "play", tap: { do: "media.play" }, grow: 1 },
        { button: "Next", icon: "next", tap: { do: "media.next" }, state: "on", grow: 1 },
      ],
      gap: 8,
    } as Element,
  ],
  faders: [
    [10, 9, 2, 3],
    {
      row: [
        {
          repeat: "wavelink.channels",
          limit: 2,
          overflow: "cut",
          across: 2,
          grow: 1,
          gap: 8,
          as: { fader: "item.level" } as Element,
        },
        { bar: "cpu.load", upright: true },
        { bar: "gpu.temp", upright: true, blocks: 10 },
      ],
      gap: 8,
      grow: 1,
    } as Element,
  ],
};

VIEWS[BARE] = [
  [0, 12, 12, 1],
  {
    row: [
      { text: "A card without a surface", style: "title" },
      { text: "A label on the page", style: "label", grow: 1 },
      { number: "cpu.load" },
      { symbol: "bell" },
      { bar: "cpu.load", grow: 1 },
    ],
    gap: 14,
    align: "center",
  } as Element,
];

const nameOf = (id: string) => `board/${id}`;

export const boardWidgets: Record<string, Widget> = Object.fromEntries(
  Object.entries(VIEWS).map(([id, [, view]]) => [
    nameOf(id),
    { format: 1, title: id, about: "For the picture of a theme.", icon: "bell", view } as unknown as Widget,
  ]),
);

export const boardOf = (size: { width: number; height: number }, theme: ThemeChoice) =>
  ({
    format: 1,
    title: "Every element",
    size,
    grid: { columns: 12, rows: 13, gap: 10, pad: 14 },
    theme,
    pinned: [
      {
        id: "rail",
        edge: "left",
        size: 72,
        rail: [
          { pages: true, labels: true },
          { key: "A key", icon: "bell", labels: true },
          { space: true },
          { id: "rail-cpu", widget: "sidegrid/value", settings: { value: "cpu.load" } },
          { id: "rail-memory", widget: "sidegrid/value", settings: { value: "mem.load" } },
        ],
      },
    ],
    pages: [
      {
        id: "one",
        title: "One",
        cards: Object.entries(VIEWS).map(([id, [at]]) => ({
          id,
          widget: nameOf(id),
          at,
          ...(id === BARE && { surface: "none" }),
        })),
      },
    ],
  }) as unknown as Screen;

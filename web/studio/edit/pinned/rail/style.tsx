// How a rail looks: ready looks as pictures, and each field of them. What nobody chose is as the theme has it, and isn't in the file.
import { useMemo } from "react";
import { takes, takesOnKeys } from "../../../../engine/theme/look.ts";
import type { Page, Pinned, RailItem, RailStyle, Screen } from "../../../../formats/types.ts";
import { Choice } from "../../../../ui/choice.tsx";
import { Group } from "../../../../ui/details.tsx";
import { Slider } from "../../../../ui/slider.tsx";
import { wornOn } from "../../../draw/one.ts";
import { useRested } from "../../../draw/rested.ts";
import { useWorn } from "../../../draw/worn.ts";
import { orNone, put } from "../../../files/fields.ts";
import { Line } from "../../../form/line.tsx";
import { Pictures } from "../../../form/pictures.tsx";
import type { Editing } from "../../editing.ts";
import { onItem } from "../changes.ts";
import { isDown } from "../items.ts";
import { isPages } from "./changes.ts";
import { lookOn, READY, wornLook } from "./looks.ts";

const THEME = { value: "theme", title: "As the theme" };
const SIZES = [THEME, { value: "S", title: "Small" }, { value: "M", title: "Medium" }, { value: "L", title: "Large" }];
const MARKS = [
  THEME,
  { value: "filled", title: "Filled" },
  { value: "outlined", title: "Outlined" },
  { value: "line", title: "A line at its side" },
  { value: "color", title: "Only by its colour" },
];
const SPACES = [
  THEME,
  { value: "close", title: "Close" },
  { value: "usual", title: "Usual" },
  { value: "wide", title: "Wide" },
];
const STANDS = [
  THEME,
  { value: "start", title: "At the start" },
  { value: "middle", title: "In the middle" },
  { value: "end", title: "At the end" },
  { value: "spread", title: "Spread over the rail" },
];
const CORNERS = [THEME, { value: "own", title: "Your own" }, { value: "pill", title: "As round as can be" }];
/** The most of a corner, and what one begins with, in px. */
const [MOST, FIRST] = [60, 12];
/** So many keys are on the pictures. */
const KEYS = 3;

/** The rail with some of its pages, and a little of the page beside it. */
function pictured(edit: Editing, { edge = "left", size = 80, rail, colors, surface, opacity }: Pinned): Screen {
  const { screen } = edit;
  const own = screen.pages.filter(({ rail }) => rail !== false).slice(0, KEYS);
  const pages = Array.from({ length: KEYS }, (_, i): Page => {
    const { title = `Page ${i + 1}`, icon = "star" } = own[i] ?? {};
    return { id: `page-${i}`, title, icon, cards: [] };
  });
  const keys: RailItem = { ...rail?.find(isPages), pages: true, which: undefined };
  const [width, height] = isDown(edge) ? [size * 2.6, size * 3.8] : [size * 8, size * 1.8];
  const item = { id: "rail", edge, size, rail: [keys], colors, surface, opacity } as Pinned;
  return {
    format: 1,
    title: "A rail",
    size: { width: Math.round(width), height: Math.round(height) },
    grid: { columns: 1, rows: 1 },
    ...wornOn(edit),
    pages: pages as Screen["pages"],
    pinned: [item],
  };
}

export function RailLook({ edit, item }: { edit: Editing; item: Pinned }) {
  const { file, page, screen } = edit;
  const { id, style = {}, rail = [] } = item;
  const { worn } = useWorn(page.theme ?? screen.theme, edit.drawn);
  const base = useRested(pictured(edit, { ...item, style: undefined }));
  const looks = useMemo(
    () =>
      READY.map(({ id, title }) => ({
        id,
        title,
        screen: { ...base, pinned: base.pinned?.map((one) => lookOn(one, id)) },
      })),
    [base],
  );
  const set = <K extends keyof RailStyle>(key: K, value: RailStyle[K] | undefined, as?: string) =>
    file.change(
      onItem(id, (now) => put(now, "style", orNone(put(now.style ?? {}, key, value)) as Pinned["style"])),
      { as: as && `${id} ${as}` },
    );
  const reset = (key: keyof RailStyle) => (style[key] === undefined ? undefined : () => set(key, undefined));
  const choice = (
    key: "icons" | "names" | "mark" | "space" | "stand",
    label: string,
    options: typeof SIZES,
    hint?: string,
  ) => (
    <Line label={label} isWide hint={hint} onReset={reset(key)}>
      <Choice
        options={options}
        value={style[key] ?? THEME.value}
        onChange={({ target }) =>
          set(key, target.value === THEME.value ? undefined : (target.value as RailStyle[typeof key]))
        }
      />
    </Line>
  );
  const corners = (key: "corners" | "keyCorners", label: string, size: string, can: boolean) => {
    const value = style[key];
    const slide = (to: number) => set(key, to, key);
    return (
      <>
        <Line label={label} isWide hint={can ? undefined : "This theme draws them itself."} onReset={reset(key)}>
          <Choice
            options={CORNERS}
            value={value === undefined ? THEME.value : value === "pill" ? value : "own"}
            disabled={!can}
            onChange={({ target }) =>
              set(key, target.value === THEME.value ? undefined : target.value === "pill" ? "pill" : FIRST)
            }
          />
        </Line>
        {typeof value === "number" && can && (
          <Line label={size}>
            <Slider value={value} max={MOST} unit="px" onDrag={slide} onValue={slide} />
          </Line>
        )}
      </>
    );
  };
  const hasNames = rail.some((one) => "labels" in one && one.labels);
  const hasSpace = rail.some((one) => "space" in one);
  return (
    <Group title="How it looks" help="pinned/how-a-rail-looks">
      <Pictures
        label="Ready looks"
        name={`mine/${edit.id}`}
        options={looks}
        value={wornLook(item)}
        onValue={(look) => file.change(onItem(id, (now) => lookOn(now, look)))}
        isWhole
      />
      {choice("icons", "Icons", SIZES)}
      {choice("names", "Names", SIZES, hasNames ? undefined : "No key shows its name now.")}
      {choice("mark", "The page that is shown", MARKS)}
      {choice("space", "Between the keys", SPACES)}
      {choice(
        "stand",
        "Where the keys stand",
        STANDS,
        hasSpace ? "The space on this rail says where they stand." : undefined,
      )}
      {corners("corners", "Corners of the rail", "How round", worn ? takes(worn.whole, item.surface).corners : true)}
      {corners("keyCorners", "Corners of the keys", "How round they are", worn ? takesOnKeys(worn.whole) : true)}
    </Group>
  );
}

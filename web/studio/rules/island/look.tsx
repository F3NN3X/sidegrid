import { useMemo } from "react";
import type { Drawn } from "../../../engine/source.ts";
import type { Island, IslandColors, Page, Screen } from "../../../formats/types.ts";
import { Choice } from "../../../ui/choice.tsx";
import { Segments } from "../../../ui/segments.tsx";
import { Slider } from "../../../ui/slider.tsx";
import { Switch } from "../../../ui/switch.tsx";
import { Small } from "../../draw/small.tsx";
import { useWorn } from "../../draw/worn.ts";
import { put } from "../../files/fields.ts";
import { MINE } from "../../files/names.ts";
import { ColorInput, HEX } from "../../form/color.tsx";
import { Fold } from "../../form/fold.tsx";
import { Line } from "../../form/line.tsx";
import { Pictures } from "../../form/pictures.tsx";
import { FontButton } from "../../pick/font/button.tsx";
import { FontDialog } from "../../pick/font/dialog.tsx";
import { FIRST, isUsual, setOne } from "./changes.ts";
import styles from "./island.module.css";
import type { Fields } from "./island.tsx";
import { LOOKS, lookOf, setLook } from "./looks.ts";

const LINES = [
  { value: "", title: "As the theme" },
  { value: "none", title: "None" },
  { value: "thin", title: "Thin" },
  { value: "glow", title: "Glows" },
];
const WEIGHTS = [
  { value: "", title: "As the theme" },
  { value: "400", title: "Regular" },
  { value: "500", title: "Medium" },
  { value: "600", title: "Semibold" },
  { value: "700", title: "Bold" },
];
const MOTIONS = [
  { value: "lively", title: "Lively" },
  { value: "smooth", title: "Smooth" },
  { value: "none", title: "Not at all" },
] as const;
const OWN: IslandColors = { back: "#101014", text: "#ffffff" } as IslandColors;
/** The least of it that has to be there, in per cent. */
const LEAST = 30;

/** A strip of the page with nothing on it but the island, large enough to tell one look from another. */
function stripOf({ screen, page }: { screen: Screen; page: Page }, island: Island): Screen {
  const { theme, font, background } = screen;
  const { off: _, rules: _r, values: _v, reserve: _s, ...rest } = island;
  return {
    format: 1,
    title: "A strip",
    size: { width: 380, height: 100 },
    grid: { columns: 1, rows: 1 },
    theme: page.theme ?? theme,
    ...(font && { font }),
    ...((page.background ?? background) && { background: page.background ?? background }),
    island: { ...rest, idle: ["time", "date"], turn: 0, edge: "top", size: "L", scale: 1, offset: 20 },
    pages: [{ id: "one", title: "One", cards: [] }],
  } as Screen;
}

interface Props extends Fields {
  name: string;
  screen: Screen;
  page: Page;
  drawn: Drawn;
}

/** How it looks: one of a few first, and then each part of it. */
export function LookPart({ name, screen, page, drawn, island, onIsland }: Props) {
  const { theme, font, background } = screen;
  const written = JSON.stringify([island, theme, font, background, page.theme, page.background]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: these are all it looks at.
  const options = useMemo(
    () =>
      LOOKS.map(({ id, title, look }) => ({
        id,
        title,
        screen: stripOf({ screen, page }, setLook(look)(island) ?? island),
      })),
    [written],
  );
  const own = (["colors", "opacity", "line", "shadow", "font", "weight", "motion"] as const).filter(
    (key) => !isUsual(island, key),
  );
  return (
    <>
      <div className={styles.fields}>
        <Pictures
          isWhole
          isUncut
          label="How it looks"
          name={name}
          options={options}
          value={lookOf(island)}
          onValue={(next) => {
            const look = LOOKS.find(({ id }) => id === next)?.look;
            if (look) onIsland(setLook(look));
          }}
        />
      </div>
      <Fold id="island.look" title="Each part of the look" changed={own.length}>
        <Each {...{ name, screen, page, drawn, island, onIsland }} />
      </Fold>
    </>
  );
}

function Each({ name, screen, page, drawn, island, onIsland }: Props) {
  const { colors = FIRST.colors, opacity = FIRST.opacity, line, weight, motion = FIRST.motion } = island;
  const palette = useWorn(page.theme ?? screen.theme, drawn).worn?.whole.palette as Record<string, string> | undefined;
  const set = <K extends keyof Island>(key: K, value: Island[K] | undefined, as?: string) =>
    onIsland(setOne(key, value), as === undefined ? undefined : { as });
  const reset = (key: keyof Island) => (isUsual(island, key) ? undefined : () => set(key, undefined));
  const isOwn = typeof colors === "object";
  const shown = (color: string) => (HEX.test(color) ? color : palette?.[color]);
  const color = (key: keyof IslandColors, label: string) =>
    isOwn && (
      <Line label={label}>
        <ColorInput
          label={label}
          value={shown(colors[key])}
          onValue={(next) =>
            onIsland(
              (now) =>
                typeof now.colors === "object"
                  ? put(now, "colors", { ...now.colors, [key]: next } as IslandColors)
                  : now,
              { as: `colors ${key}` },
            )
          }
        />
      </Line>
    );
  const see = (through: number) => set("opacity", 100 - through, "opacity");
  const weights =
    weight === undefined || WEIGHTS.some(({ value }) => value === String(weight))
      ? WEIGHTS
      : [...WEIGHTS, { value: String(weight), title: String(weight) }];
  return (
    <>
      <Line isTall label="Colours" onReset={reset("colors")}>
        <Segments
          options={[
            { value: "theme", title: "As the theme" },
            { value: "black", title: "Black" },
            { value: "own", title: "Your own" },
          ]}
          value={isOwn ? "own" : colors}
          onValue={(next) => (next === "own" ? !isOwn && set("colors", OWN) : set("colors", next))}
        />
      </Line>
      {color("back", "Behind the text")}
      {color("text", "Text")}
      <Line label="See-through" hint="What is behind it is blurred then." onReset={reset("opacity")}>
        <Slider value={100 - opacity} max={100 - LEAST} step={5} unit="%" onDrag={see} onValue={see} />
      </Line>
      <Line isWide label="Line round it" onReset={reset("line")}>
        <Choice
          options={LINES}
          value={line ?? ""}
          onChange={({ target }) => set("line", (target.value || undefined) as Island["line"])}
        />
      </Line>
      <Line label="Shadow">
        <Switch checked={island.shadow !== false} onChange={({ target }) => set("shadow", target.checked)} />
      </Line>
      <FontLine {...{ name, screen, page, island, onIsland }} />
      <Line isWide label="How heavy the letters are" onReset={reset("weight")}>
        <Choice
          options={weights}
          value={weight === undefined ? "" : String(weight)}
          onChange={({ target }) => set("weight", target.value ? Number(target.value) : undefined)}
        />
      </Line>
      <Line isTall label="How it moves" onReset={reset("motion")}>
        <Segments options={MOTIONS} value={motion} onValue={(next) => set("motion", next)} />
      </Line>
    </>
  );
}

function FontLine({ name, screen, page, island, onIsland }: Omit<Props, "drawn">) {
  const { font } = island;
  const strip = (own: string | undefined) => stripOf({ screen, page }, put(island, "font", own));
  const set = (next: string | undefined) => onIsland(setOne("font", next?.slice(MINE.length)));
  return (
    <Line isWide label="Font" onReset={font === undefined ? undefined : () => set(undefined)}>
      <FontButton
        value={font === undefined ? undefined : `${MINE}${font}`}
        none="As the theme"
        opens={(close) => (
          <FontDialog
            title="Font of the island"
            value={font === undefined ? undefined : `${MINE}${font}`}
            onUse={set}
            onClose={close}
          >
            {(chosen) => <Strip name={name} screen={strip(chosen?.slice(MINE.length))} />}
          </FontDialog>
        )}
      />
    </Line>
  );
}

/** The same one as long as the font is. */
function Strip({ name, screen }: { name: string; screen: Screen }) {
  const written = JSON.stringify(screen);
  const same = useMemo(() => JSON.parse(written) as Screen, [written]);
  return <Small name={name} screen={same} />;
}

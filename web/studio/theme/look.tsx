// The box and the text of one part, as the theme has them and as the user wants them.
import { styled } from "../../engine/theme/box.ts";
import { readOn } from "../../engine/theme/colors.ts";
import { behind, plainOf } from "../../engine/theme/paint.ts";
import { behindCards, type Whole } from "../../engine/theme/whole.ts";
import type { Box, Fill, LineStyle, TextStyle } from "../../formats/types.ts";
import { Choice } from "../../ui/choice.tsx";
import { Details, Group } from "../../ui/details.tsx";
import { Slider } from "../../ui/slider.tsx";
import { Switch } from "../../ui/switch.tsx";
import { ROLES } from "../form/color.tsx";
import { Line } from "../form/line.tsx";
import { inWords } from "../form/words.ts";
import { type Fields, setStyle } from "./changes.ts";
import type { Theming } from "./editing.ts";
import styles from "./panel.module.css";
import { PARTS, type PartName } from "./parts.ts";

const AS_IS = "as-is";
const NONE = "none";
const NAMES: Record<string, string> = { ...ROLES, screen: "Behind the cards", level: "How high the value is" };

/** `accent/40` is Accent, 40 %. */
function colorName(color: string): string {
  const [name = "", share] = color.split("/");
  const title = name.startsWith("#") ? name : (NAMES[name] ?? inWords(name.replace(/^my-/, "")));
  return share ? `${title}, ${share} %` : title;
}

interface ColorProps {
  /** What the user chose: a colour by its name, null for none, or something of another making. Undefined: nothing. */
  mine: unknown;
  names: string[];
  hasNone?: boolean;
  onValue: (color: string | null | undefined) => void;
}

function ColorChoice({ mine, names, hasNone, onValue }: ColorProps) {
  const now = mine === undefined ? AS_IS : mine === null ? NONE : typeof mine === "string" ? mine : "own";
  const known = [AS_IS, NONE, ...names];
  const options = [
    { value: AS_IS, title: "As the theme" },
    ...(hasNone || now === NONE ? [{ value: NONE, title: "None" }] : []),
    ...(now === "own" ? [{ value: now, title: "Several" }] : []),
    ...(!known.includes(now) && now !== "own" ? [{ value: now, title: colorName(now) }] : []),
    ...names.map((name) => ({ value: name, title: colorName(name) })),
  ];
  const choose = (to: string) => to !== "own" && onValue(to === AS_IS ? undefined : to === NONE ? null : to);
  return <Choice options={options} value={now} onChange={({ target }) => choose(target.value)} />;
}

const KINDS = [
  { value: "round", title: "Round" },
  { value: "squircle", title: "Smooth" },
  { value: "cut", title: "Cut off" },
  { value: "notch", title: "Notched" },
  { value: "scoop", title: "Hollow" },
  { value: "square", title: "Square" },
];

/** One corner for all of them, as its kind and its px. A box with others has a size to begin with. */
function cornerOf(corners: Box["corners"]): { kind: string; size: number } {
  if (typeof corners === "number") return { kind: corners > 0 ? "round" : "square", size: corners };
  const [, kind = "round", size] =
    /^(square|squircle|round|cut|notch|scoop)(?: (\d+(?:\.\d+)?))?$/.exec(`${corners}`) ?? [];
  return { kind, size: Math.round(Number(size ?? 12)) };
}

const SHADOWS: Record<string, NonNullable<Box["shadow"]>> = {
  soft: { y: 4, blur: 14, color: "shadow/35" },
  deep: { y: 10, blur: 30, color: "shadow/60" },
};
const GLOWS: Record<string, NonNullable<Box["glow"]>> = {
  soft: { size: 10, color: "accent/40" },
  strong: { size: 22, color: "accent/70" },
};

/** One of a few that are ready, or none. */
function Ready<T>({
  mine,
  ready,
  onValue,
}: {
  mine: T | null | undefined;
  ready: Record<string, T>;
  onValue: (one: T | null | undefined) => void;
}) {
  const found = Object.keys(ready).find((name) => JSON.stringify(ready[name]) === JSON.stringify(mine));
  const now = mine === undefined ? AS_IS : mine === null ? NONE : (found ?? "own");
  const options = [
    { value: AS_IS, title: "As the theme" },
    { value: NONE, title: "None" },
    ...(now === "own" ? [{ value: now, title: "Of your own" }] : []),
    ...Object.keys(ready).map((name) => ({ value: name, title: inWords(name) })),
  ];
  const choose = (to: string) => to !== "own" && onValue(to === AS_IS ? undefined : to === NONE ? null : ready[to]);
  return <Choice options={options} value={now} onChange={({ target }) => choose(target.value)} />;
}

const WEIGHTS = [
  { value: 300, title: "Light" },
  { value: 400, title: "Normal" },
  { value: 500, title: "Medium" },
  { value: 600, title: "Half bold" },
  { value: 700, title: "Bold" },
  { value: 800, title: "Heavy" },
];
const CASES = [
  { value: "normal", title: "As written" },
  { value: "upper", title: "Capitals" },
  { value: "lower", title: "Small letters" },
];

/** Whether text of this part has to move to be read where it stands, and to which colour. */
function movedOn({ styles, palette, ...rest }: Whole, part: string): string | undefined {
  const own = styles.get(part);
  const color = plainOf(own?.text?.fill as Fill | undefined);
  if (!color || !Object.hasOwn(palette, color)) return undefined;
  const cards = behind(styles.get("card")?.box?.fill, behindCards({ styles, palette, ...rest }), palette);
  const grounds = behind(own?.box?.fill, cards, palette);
  return grounds.map((ground) => readOn(palette, ground, 4.5)[color]).find((moved) => moved !== undefined);
}

const number = (value: unknown, usual: number) => (typeof value === "number" ? value : usual);

interface Props {
  theming: Theming;
  part: PartName;
  onClose: () => void;
}

export function Look({ theming, part, onClose }: Props) {
  const { worn, changes, setChanges, title } = theming;
  const kind = PARTS[part];
  if (!kind || !worn) return null;
  const { whole, theme } = worn;
  const now = whole.styles.get(part) ?? {};
  const mine = changes?.styles?.[part] ?? {};
  const names = [...Object.keys(NAMES).filter((name) => name !== "level"), ...Object.keys(theme.colors)];
  const colors = [...new Set(names)];
  const set = <K extends keyof Fields, F extends keyof Fields[K]>(of: K, field: F, value: Fields[K][F] | undefined) =>
    setChanges(setStyle(part, of, field, value), { as: `${part} ${of} ${String(field)}` });
  /** The way back for one field, when it was changed. */
  const back = <K extends keyof Fields>(of: K, ...fields: (keyof Fields[K])[]) => {
    const changed = fields.filter((field) => (mine[of] as Fields[K] | undefined)?.[field] !== undefined);
    return changed.length === 0 ? undefined : () => changed.forEach((field) => void set(of, field, undefined));
  };
  const line: LineStyle | null = now.box?.line === undefined ? null : styled(now.box.line);
  const corner = cornerOf(now.box?.corners);
  const putCorner = (kind: string, size: number) =>
    set("box", "corners", kind === "square" ? "square" : `${kind} ${size}`);
  const text: TextStyle = now.text ?? {};
  const moved = mine.text?.fill === undefined ? undefined : movedOn(whole, part);
  const fonts = [...new Set(["body", ...(theme.fonts ?? []).map(({ name }) => name), "mono"])];
  const pad = number(now.box?.pad, 12);
  return (
    <Details title={kind.title} about={`Everywhere in ${title}`} onClose={onClose}>
      {(kind.has as readonly string[]).includes("text") && (
        <Group title="Text">
          <Line
            isWide
            label="Colour"
            onReset={back("text", "fill")}
            hint={moved && `This is hard to read where it stands, so it is drawn as ${moved}.`}
          >
            <ColorChoice mine={mine.text?.fill} names={colors} onValue={(to) => set("text", "fill", to ?? undefined)} />
          </Line>
          {part !== "icon" && (
            <>
              <Line isWide label="Font" onReset={back("text", "font")}>
                <Choice
                  value={mine.text?.font ?? AS_IS}
                  options={[
                    { value: AS_IS, title: "As the theme" },
                    ...fonts.map((name) => ({ value: name, title: name === "body" ? "The usual one" : inWords(name) })),
                  ]}
                  onChange={({ target }) => set("text", "font", target.value === AS_IS ? undefined : target.value)}
                />
              </Line>
              <Line isWide label="Weight" onReset={back("text", "weight")}>
                <Choice
                  value={String(mine.text?.weight ?? AS_IS)}
                  options={[
                    { value: AS_IS, title: "As the theme" },
                    ...WEIGHTS.map(({ value, title }) => ({ value: String(value), title })),
                  ]}
                  onChange={({ target }) =>
                    set("text", "weight", target.value === AS_IS ? undefined : Number(target.value))
                  }
                />
              </Line>
              <Line isWide label="Letters" onReset={back("text", "case")}>
                <Choice
                  value={mine.text?.case ?? AS_IS}
                  options={[{ value: AS_IS, title: "As the theme" }, ...CASES]}
                  onChange={({ target }) =>
                    set("text", "case", target.value === AS_IS ? undefined : (target.value as TextStyle["case"]))
                  }
                />
              </Line>
              <Line label="Between letters" onReset={back("text", "spacing")}>
                <Slider
                  value={Math.round(number(text.spacing, 0) * 100)}
                  min={-5}
                  max={40}
                  unit="%"
                  onDrag={(to) => set("text", "spacing", to / 100)}
                  onValue={(to) => set("text", "spacing", to / 100)}
                />
              </Line>
              <Line label="Size" onReset={back("text", "scale")}>
                <Slider
                  value={Math.round(number(text.scale, 1) * 100)}
                  min={80}
                  max={130}
                  step={5}
                  unit="%"
                  onDrag={(to) => set("text", "scale", to / 100)}
                  onValue={(to) => set("text", "scale", to / 100)}
                />
              </Line>
              <Line label="Leaning" onReset={back("text", "slant")}>
                <Switch checked={text.slant === true} onChange={({ target }) => set("text", "slant", target.checked)} />
              </Line>
            </>
          )}
        </Group>
      )}
      {(kind.has as readonly string[]).includes("box") && (
        <Group title="Box">
          <Line isWide label="Filled with" onReset={back("box", "fill")}>
            <ColorChoice hasNone mine={mine.box?.fill} names={colors} onValue={(to) => set("box", "fill", to)} />
          </Line>
          <Line isWide label="Edge" onReset={back("box", "line")}>
            <ColorChoice
              hasNone
              mine={mine.box?.line === undefined ? undefined : (styled(mine.box.line)?.color ?? null)}
              names={colors}
              onValue={(color) => set("box", "line", color && { ...line, color, width: number(line?.width, 1) })}
            />
          </Line>
          {line && (
            <Line label="Width of the edge">
              <Slider
                value={number(line.width, 1)}
                max={8}
                unit="px"
                onDrag={(width) => set("box", "line", { ...line, width })}
                onValue={(width) => set("box", "line", { ...line, width })}
              />
            </Line>
          )}
          <Line isWide label="Corners" onReset={back("box", "corners")}>
            <Choice
              value={mine.box?.corners === undefined ? AS_IS : corner.kind}
              options={[{ value: AS_IS, title: "As the theme" }, ...KINDS]}
              onChange={({ target }) =>
                target.value === AS_IS ? set("box", "corners", undefined) : putCorner(target.value, corner.size || 12)
              }
            />
          </Line>
          {mine.box?.corners !== undefined && corner.kind !== "square" && (
            <Line label="Size of the corners">
              <Slider
                value={corner.size}
                min={1}
                max={60}
                unit="px"
                onDrag={(size) => putCorner(corner.kind, size)}
                onValue={(size) => putCorner(corner.kind, size)}
              />
            </Line>
          )}
          {part === "card" && (
            <Line label="Room inside" onReset={back("box", "pad")}>
              <Slider
                value={pad}
                max={40}
                unit="px"
                onDrag={(to) => set("box", "pad", to)}
                onValue={(to) => set("box", "pad", to)}
              />
            </Line>
          )}
          <Line isWide label="Shadow" onReset={back("box", "shadow")}>
            <Ready mine={mine.box?.shadow} ready={SHADOWS} onValue={(to) => set("box", "shadow", to)} />
          </Line>
          <Line isWide label="Glow" onReset={back("box", "glow")}>
            <Ready mine={mine.box?.glow} ready={GLOWS} onValue={(to) => set("box", "glow", to)} />
          </Line>
        </Group>
      )}
      <Group>
        <p className={styles.about}>A warning, or a key that is on, keeps the look the theme gives it.</p>
      </Group>
    </Details>
  );
}

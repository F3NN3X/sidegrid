import type { Card, Widget } from "../../../formats/types.ts";
import { MenuButton } from "../../../ui/menu.tsx";
import { Segments } from "../../../ui/segments.tsx";
import { Slider } from "../../../ui/slider.tsx";
import { Switch } from "../../../ui/switch.tsx";
import { useWorn } from "../../draw/worn.ts";
import { ColorInput, HEX, ROLES } from "../../form/color.tsx";
import { Fold } from "../../form/fold.tsx";
import { Line } from "../../form/line.tsx";
import type { Editing } from "../editing.ts";
import { orNone, put } from "./changes.ts";
import { usePalette } from "./palette.ts";
import type { SetCard } from "./panel.tsx";

/** Those that are seen on every card. The others are asked for. */
const FIRST = 3;
const roles = Object.keys(ROLES) as (keyof typeof ROLES)[];
const SURFACES = [
  { value: "theme", title: "Theme" },
  { value: "plain", title: "Plain" },
  { value: "none", title: "None" },
] as const;

export interface DressProps {
  edit: Editing;
  card: Card;
  widget: Widget | undefined;
  setCard: SetCard;
  /** Of several cards at once: what isn't the same on all of them, by its field or its role. `card` hasn't got it then. */
  differs?: ReadonlySet<string>;
}

const NONE: ReadonlySet<string> = new Set();
export const DIFFER = "Not the same on all of them";

function Colors({ edit, card: { colors = {} }, setCard, differs = NONE }: DressProps) {
  const palette = usePalette(edit);
  const set = (role: string, color: string | undefined, as?: string) =>
    setCard((now) => put(now, "colors", orNone(put(now.colors ?? {}, role, color))), { as });
  // One that this version has no words for is shown by its name.
  const named = [
    ...new Set([...roles.slice(0, FIRST), ...Object.keys(colors), ...roles.filter((role) => differs.has(role))]),
  ];
  const others = roles.filter((role) => !named.includes(role));
  return (
    <>
      {named.map((role) => {
        const color = colors[role];
        const shown = color && HEX.test(color) ? color : palette?.[color ?? role];
        return (
          <Line
            key={role}
            label={ROLES[role as keyof typeof ROLES] ?? role}
            hint={differs.has(role) && DIFFER}
            onReset={color === undefined && !differs.has(role) ? undefined : () => set(role, undefined)}
          >
            <ColorInput
              label={ROLES[role as keyof typeof ROLES] ?? role}
              value={shown}
              onValue={(next) => set(role, next, `color ${role}`)}
            />
          </Line>
        );
      })}
      <MenuButton
        icon="plus"
        label="Another colour"
        items={others.map((role) => ({
          id: role,
          title: ROLES[role],
          onChoose: () => set(role, HEX.test(palette?.[role] ?? "") ? palette?.[role] : "#808080"),
        }))}
      >
        Another colour
      </MenuButton>
    </>
  );
}

/** How the card itself looks: what it wears otherwise than the theme says. */
export function Dress(props: DressProps) {
  const { edit, card, setCard, differs = NONE } = props;
  const { colors = {}, surface, opacity, scale, effects } = card;
  const set = <K extends keyof Card>(key: K, value: Card[K] | undefined, as?: string) =>
    setCard((now) => put(now, key, value), { as });
  const about = (key: keyof Card, isOwn: boolean) => ({
    hint: differs.has(key) && DIFFER,
    onReset: isOwn || differs.has(key) ? () => set(key as "scale", undefined) : undefined,
  });
  const most = 100 - (useWorn(edit.page.theme ?? edit.screen.theme, edit.drawn).worn?.whole.least ?? 0);
  const usual = edit.screen.cards?.opacity ?? 100;
  const own = [surface, opacity, scale, effects].filter((one) => one !== undefined).length;
  // How it is shaped is a group of its own: see shape.tsx.
  const others = [...differs].filter((one) => !one.startsWith("look.")).length;
  const see = (through: number) => set("opacity", 100 - through === usual ? undefined : 100 - through, "opacity");
  const size = (percent: number) => set("scale", percent === 100 ? undefined : percent / 100, "scale");
  return (
    <Fold id="card.look" title="Look of the card" changed={own + Object.keys(colors).length + others}>
      <Line label="Surface" hint={differs.has("surface") && DIFFER}>
        <Segments
          options={SURFACES}
          value={differs.has("surface") ? undefined : (surface ?? "theme")}
          onValue={(next) => set("surface", next === "theme" ? undefined : next)}
        />
      </Line>
      <Line label="See-through" {...about("opacity", opacity !== undefined)}>
        <Slider
          value={Math.min(most, Math.round(100 - (opacity ?? usual)))}
          max={most}
          unit="%"
          onDrag={see}
          onValue={see}
        />
      </Line>
      <Line
        label="Content size"
        {...about("scale", scale !== undefined)}
        hint={differs.has("scale") ? DIFFER : (scale ?? 1) > 1 && "Only as far as the card has room for it."}
      >
        <Slider
          value={Math.round((scale ?? 1) * 100)}
          min={70}
          max={200}
          step={5}
          unit="%"
          onDrag={size}
          onValue={size}
        />
      </Line>
      <Line label="Effects of the theme" hint={differs.has("effects") && DIFFER}>
        <Switch
          checked={effects !== false}
          onChange={({ target }) => set("effects", target.checked ? undefined : false)}
        />
      </Line>
      <Colors {...props} />
    </Fold>
  );
}

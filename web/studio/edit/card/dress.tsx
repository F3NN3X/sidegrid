import type { Card, Widget } from "../../../formats/types.ts";
import { MenuButton } from "../../../ui/menu.tsx";
import { Segments } from "../../../ui/segments.tsx";
import { Slider } from "../../../ui/slider.tsx";
import { Switch } from "../../../ui/switch.tsx";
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

interface Props {
  edit: Editing;
  card: Card;
  widget: Widget | undefined;
  setCard: SetCard;
}

function Colors({ edit, card: { colors = {} }, setCard }: Props) {
  const palette = usePalette(edit);
  const set = (role: string, color: string | undefined, as?: string) =>
    setCard((now) => put(now, "colors", orNone(put(now.colors ?? {}, role, color))), { as });
  // One that this version has no words for is shown by its name.
  const named = [...new Set([...roles.slice(0, FIRST), ...Object.keys(colors)])];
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
            onReset={color === undefined ? undefined : () => set(role, undefined)}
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
export function Dress(props: Props) {
  const { edit, card, setCard } = props;
  const { colors = {}, surface, opacity, scale, effects } = card;
  const set = <K extends keyof Card>(key: K, value: Card[K] | undefined, as?: string) =>
    setCard((now) => put(now, key, value), { as });
  const usual = edit.screen.cards?.opacity ?? 100;
  const own = [surface, opacity, scale, effects].filter((one) => one !== undefined).length;
  const see = (through: number) => set("opacity", 100 - through === usual ? undefined : 100 - through, "opacity");
  const size = (percent: number) => set("scale", percent === 100 ? undefined : percent / 100, "scale");
  return (
    <Fold id="card.look" title="Look of the card" changed={own + Object.keys(colors).length}>
      <Line label="Surface">
        <Segments
          options={SURFACES}
          value={surface ?? "theme"}
          onValue={(next) => set("surface", next === "theme" ? undefined : next)}
        />
      </Line>
      <Line label="See-through" onReset={opacity === undefined ? undefined : () => set("opacity", undefined)}>
        <Slider value={Math.round(100 - (opacity ?? usual))} unit="%" onDrag={see} onValue={see} />
      </Line>
      <Line label="Content size" onReset={scale === undefined ? undefined : () => set("scale", undefined)}>
        <Slider
          value={Math.round((scale ?? 1) * 100)}
          min={70}
          max={150}
          step={5}
          unit="%"
          onDrag={size}
          onValue={size}
        />
      </Line>
      <Line label="Effects of the theme">
        <Switch
          checked={effects !== false}
          onChange={({ target }) => set("effects", target.checked ? undefined : false)}
        />
      </Line>
      <Colors {...props} />
    </Fold>
  );
}

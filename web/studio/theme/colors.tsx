import { nudges } from "../../engine/theme/colors.ts";
import type { Colors as Raw } from "../../formats/types.ts";
import { Group } from "../../ui/details.tsx";
import { MenuButton } from "../../ui/menu.tsx";
import { ColorInput, HEX, ROLES } from "../form/color.tsx";
import { Line } from "../form/line.tsx";
import { inWords } from "../form/words.ts";
import { keyOf, setColor } from "./changes.ts";
import { listed, paletteOf } from "./choice.ts";
import type { Theming } from "./editing.ts";

/** The four that every theme has: the others come from them. */
const FIRST = ["accent", "screen", "card", "text"];
const NAMES: Record<string, string> = { ...ROLES, screen: "Behind the cards" };
const nameOf = (role: string) => NAMES[role] ?? inWords(role.replace(/^my-/, ""));

/** What of it can't be read on the card as it is, in a sentence: the text is drawn so that it can, and the colour stays as it was chosen. */
function hintOf(role: string, palette: Record<string, string>, mine: Raw): string | undefined {
  const moved = nudges(palette);
  if (role === "card" && mine.card !== undefined && moved.length > 0) {
    const names = listed(moved.map((one) => nameOf(one.role).toLowerCase()));
    return `On this, text in some colours is hard to read: ${names}. It is drawn in a shade that can be read.`;
  }
  const own = moved.find((one) => one.role === role);
  if (!own || mine[role] === undefined) return undefined;
  return `This is hard to read on a card (${own.had.toFixed(1)} to 1, and it should be 4.5). Text in it is drawn as ${own.now}.`;
}

/** The colours of the palette that is on. */
export function Colors({ theming }: { theming: Theming }) {
  const { theme, worn, choice, changes, setChanges } = theming;
  if (!theme || !worn) return null;
  const key = keyOf(theme, choice.palette);
  const mine = changes?.colors?.[key] ?? {};
  const { palette } = worn.whole;
  const all = [...new Set([...FIRST, ...Object.keys(ROLES), ...Object.keys(theme.colors)])];
  const named = [...new Set([...FIRST, ...all.filter((role) => mine[role] !== undefined)])];
  const set = (role: string, color: string | undefined, as?: string) => setChanges(setColor(key, role, color), { as });
  const title = paletteOf(theme, key)?.title ?? (theme.palettes?.length ? inWords(theme.palette ?? "standard") : "");
  return (
    <Group title={title ? `Colours of ${title}` : "Colours"}>
      {named.map((role) => (
        <Line
          key={role}
          label={nameOf(role)}
          hint={hintOf(role, palette, mine)}
          onReset={mine[role] === undefined ? undefined : () => set(role, undefined)}
        >
          <ColorInput
            label={nameOf(role)}
            value={palette[role]}
            onValue={(color) => set(role, color, `color ${key} ${role}`)}
          />
        </Line>
      ))}
      <MenuButton
        icon="plus"
        label="Another colour"
        items={all
          .filter((role) => !named.includes(role))
          .map((role) => ({
            id: role,
            title: nameOf(role),
            onChoose: () => set(role, HEX.test(palette[role] ?? "") ? palette[role] : "#808080"),
          }))}
      >
        Another colour
      </MenuButton>
    </Group>
  );
}

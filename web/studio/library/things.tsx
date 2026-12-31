// What else is the user's own: templates, themes and widgets. They are drawn, and what uses them is in the screens.
import { useMemo } from "react";
import type { Screen, WireUse } from "../../formats/types.ts";
import { Button, Buttons } from "../../ui/button.tsx";
import { Details, Group } from "../../ui/details.tsx";
import type { IconName } from "../../ui/icon.tsx";
import type { Around, Part } from "../draw/around.ts";
import { Small } from "../draw/small.tsx";
import { asUse, placesOfTheme, placesOfWidget } from "../draw/used.ts";
import { Uses } from "../draw/uses.tsx";
import { MINE } from "../files/names.ts";
import { go } from "../frame/address.ts";
import { Thing, Things } from "./tiles.tsx";
import { count } from "./words.ts";

/** What a theme is shown on. */
const STARTER = "sidegrid/starter";
const USUAL = { width: 400, height: 300 };

export interface Own {
  /** Such as `mine/desk`. */
  name: string;
  title: string;
  /** What it is drawn as. Left out: it can't be used now. */
  screen?: Screen;
  uses: WireUse[];
}

export interface OwnGroup {
  id: string;
  title: string;
  icon: IconName;
  none: string;
  of: (around: Around) => Own[];
}

const mine = <T,>(parts: ReadonlyMap<string, Part<T>>) =>
  [...parts.values()].filter(({ name }) => name.startsWith(MINE));

const templates = (around: Around): Own[] =>
  mine(around.screens)
    .filter(({ doc }) => doc?.template)
    .map(({ name, doc }) => ({ name, title: doc?.title ?? name, screen: doc, uses: [] }));

function themes(around: Around): Own[] {
  const starter = around.screens.get(STARTER)?.doc;
  return mine(around.themes).map(({ name, doc }) => ({
    name,
    title: doc?.title ?? name,
    screen: doc && starter && { ...starter, theme: name },
    uses: placesOfTheme(around, name).map(asUse),
  }));
}

function widgets(around: Around): Own[] {
  return mine(around.widgets).map(({ name, doc }) => ({
    name,
    title: doc?.title ?? name,
    screen: doc && {
      format: 1,
      title: doc.title,
      size: doc.size?.usual ?? doc.size?.min ?? USUAL,
      grid: { columns: 1, rows: 1, gap: 0, pad: 8 },
      theme: "sidegrid/classic",
      pages: [{ id: "one", title: "", cards: [{ id: "one", widget: name, at: [0, 0, 1, 1] }] }],
    },
    uses: placesOfWidget(around, name).map(asUse),
  }));
}

export const OWN: OwnGroup[] = [
  {
    id: "templates",
    title: "Templates",
    icon: "template",
    none: "Reuse your screens as starting points for new ones.",
    of: templates,
  },
  { id: "themes", title: "Themes", icon: "palette", none: "Your custom themes appear here.", of: themes },
  { id: "widgets", title: "Widgets", icon: "widgets", none: "Your custom widgets appear here.", of: widgets },
];

/** Drawn again only when something of the part is another one. */
export function useOwn(around: Around | undefined): Record<string, Own[]> {
  return useMemo(() => Object.fromEntries(OWN.map(({ id, of }) => [id, around ? of(around) : []])), [around]);
}

function about({ screen, uses }: Own, group: string): string {
  if (!screen) return "Can't be used";
  if (group === "templates") return count(screen.pages.length, "page");
  return uses.length === 0 ? "Not used" : count(uses.length, "screen");
}

export function OwnThings(props: { group: OwnGroup; all: Own[]; chosen?: string; onChoose: (name: string) => void }) {
  return (
    <Things label={props.group.title}>
      {props.all.map((own) => (
        <Thing
          key={own.name}
          title={own.title}
          about={about(own, props.group.id)}
          on={own.name === props.chosen}
          onChoose={() => props.onChoose(own.name)}
        >
          {own.screen && <Small name={own.name} screen={own.screen} />}
        </Thing>
      ))}
    </Things>
  );
}

interface DetailsProps {
  group: OwnGroup;
  own: Own;
  /** Left out: it isn't deleted here. */
  onDelete?: () => void;
  onClose: () => void;
}

export function OwnDetails({ group, own, onDelete, onClose }: DetailsProps) {
  const isTemplate = group.id === "templates";
  return (
    <Details title={own.title} about={own.name} onClose={onClose}>
      <Group>
        {own.screen && <Small name={own.name} screen={own.screen} />}
        {onDelete && (
          <Buttons>
            {isTemplate && <Button onClick={() => go("edit", own.name.slice(MINE.length))}>Open in Edit</Button>}
            <Button icon="trash" onClick={onDelete}>
              Delete
            </Button>
          </Buttons>
        )}
      </Group>
      {!isTemplate && (
        <Group title="Used in">{own.uses.length > 0 ? <Uses uses={own.uses} open /> : <p>No screen uses it.</p>}</Group>
      )}
    </Details>
  );
}

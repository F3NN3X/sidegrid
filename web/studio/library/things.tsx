// What else is the user's own: templates, themes and widgets. They are drawn, and what uses them is in the screens.
import { useMemo } from "react";
import type { Screen, WireUse } from "../../formats/types.ts";
import { Button, Buttons } from "../../ui/button.tsx";
import { Details, Group } from "../../ui/details.tsx";
import type { IconName } from "../../ui/icon.tsx";
import type { Around, Part } from "../draw/around.ts";
import { Small } from "../draw/small.tsx";
import { Uses } from "../draw/uses.tsx";
import { go } from "../frame/address.ts";
import { Thing, Things } from "./tiles.tsx";
import { count } from "./words.ts";

const MINE = "mine/";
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
const themeOf = (choice: Screen["theme"] | undefined) => (typeof choice === "string" ? choice : choice?.use);

type Page = Screen["pages"][number];

/** The user's screens that have it, and where. */
function usesOf(around: Around, onPage: (page: Page) => boolean, onAll: (screen: Screen) => boolean): WireUse[] {
  return mine(around.screens).flatMap(({ name, doc }) => {
    if (!doc) return [];
    const pages = doc.pages.filter(onPage).map(({ id, title }) => title ?? id);
    const everywhere = onAll(doc);
    if (pages.length === 0 && !everywhere) return [];
    return [{ kind: "screens", id: name.slice(MINE.length), title: doc.title, pages, everywhere } as const];
  });
}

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
    uses: usesOf(
      around,
      ({ theme }) => themeOf(theme) === name,
      ({ theme }) => themeOf(theme) === name,
    ),
  }));
}

function widgets(around: Around): Own[] {
  const has = (list: readonly object[], name: string) => list.some((one) => "widget" in one && one.widget === name);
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
    uses: usesOf(
      around,
      ({ cards }) => has(cards, name),
      ({ pinned = [] }) => has([...pinned, ...pinned.flatMap(({ rail = [] }) => rail)], name),
    ),
  }));
}

export const OWN: OwnGroup[] = [
  {
    id: "templates",
    title: "Templates",
    icon: "template",
    none: "A template is a screen of yours that new screens can start from.",
    of: templates,
  },
  { id: "themes", title: "Themes", icon: "palette", none: "A theme you made yourself is here.", of: themes },
  { id: "widgets", title: "Widgets", icon: "widgets", none: "A widget you made yourself is here.", of: widgets },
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

export function OwnDetails({ group, own, onClose }: { group: OwnGroup; own: Own; onClose: () => void }) {
  const isTemplate = group.id === "templates";
  return (
    <Details title={own.title} about={own.name} onClose={onClose}>
      <Group>
        {own.screen && <Small name={own.name} screen={own.screen} />}
        {isTemplate && (
          <Buttons>
            <Button onClick={() => go("edit", own.name.slice(MINE.length))}>Open in Edit</Button>
          </Buttons>
        )}
      </Group>
      {!isTemplate && (
        <Group title="Used in">{own.uses.length > 0 ? <Uses uses={own.uses} open /> : <p>No screen uses it.</p>}</Group>
      )}
    </Details>
  );
}

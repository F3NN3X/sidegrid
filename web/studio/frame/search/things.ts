// All that search can find, made when it opens and again when something there is changes.
import articles from "virtual:help/list";
import type { WireConnectionKind } from "../../../formats/types.ts";
import type { Around } from "../../draw/around.ts";
import { lastOpen, ownOf } from "../../draw/own.ts";
import { isEditor } from "../../editor.ts";
import { openHelp } from "../../help/open.ts";
import { widgetsOf } from "../../pick/widget/kinds.ts";
import { go } from "../address.ts";
import { openSettings } from "../app.ts";
import { chooseFile } from "../open/files.tsx";
import { isShut, SECTIONS } from "../sections.ts";
import type { Thing } from "./find.ts";
import { offersNow } from "./offers.ts";

const section = (id: string, title: string, run: () => void): Thing => ({
  id: `section:${id}`,
  kind: "Section",
  title,
  run,
});

const action = (title: string, run: () => void): Thing => ({ id: `do:${title}`, kind: "Do", title, run });

function places(): Thing[] {
  return [
    ...SECTIONS.filter(({ id, of }) => !of && !isShut(id)).map(({ id, title }) => section(id, title, () => go(id))),
    section("help", "Help", () => openHelp()),
    // What another PC can't do isn't offered there.
    ...(isEditor ? [] : placesHere()),
  ];
}

function placesHere(): Thing[] {
  return [
    section("settings", "Settings", () => openSettings()),
    section("values", "All values", () => go("sources", "values")),
    section("connections", "Connections", () => go("sources", "connections")),
    section("agents", "Coding agents", () => go("sources", "agents")),
  ];
}

function things(shortcuts: () => void): Thing[] {
  return [
    action("New screen", () => go("screens", "new")),
    action("New widget", () => go("builder", "new")),
    action("Open a file…", chooseFile),
    ...offersNow().map(({ title, run }) => action(title, run)),
    ...(isEditor ? [] : [action("Go through the first start again", () => go("first-run"))]),
    action("Keyboard shortcuts", shortcuts),
  ];
}

function screensOf(around: Around): Thing[] {
  return ownOf(around).flatMap(({ id, title }) => [
    { id: `screen:${id}`, kind: "Screen" as const, title, run: () => go("edit", id) },
    ...(around.screens.get(`mine/${id}`)?.doc?.pages ?? []).map((page) => ({
      id: `page:${id}/${page.id}`,
      kind: "Page" as const,
      title: page.title ?? page.id,
      about: title,
      run: () => go("edit", id, page.id),
    })),
  ]);
}

/** A theme is tried on the screen that was open last. Without a screen of the user's there is nothing to try it on. */
function themesOf(around: Around): Thing[] {
  const [screen, page] = lastOpen(ownOf(around)) ?? [];
  if (screen === undefined) return [];
  const on = page ?? around.screens.get(`mine/${screen}`)?.doc?.pages[0]?.id;
  if (on === undefined) return [];
  return [...around.themes.values()].flatMap(({ name, doc }) =>
    doc
      ? [{ id: `theme:${name}`, kind: "Theme" as const, title: doc.title, run: () => go("theme", screen, on, name) }]
      : [],
  );
}

function connectionsOf(around: Around, kinds: readonly WireConnectionKind[]): Thing[] {
  const own = [...around.connections, ...around.places];
  const kindOf = (of: string, kind: string) =>
    kinds.find((one) => one.for === (of.startsWith("pkg.") ? `${of.slice(4)}/${kind}` : of));
  const there = own.map((one) => {
    const kind = kindOf(one.of, "kind" in one ? String(one.kind) : "");
    return {
      id: `connection:${one.id}`,
      kind: "Connection" as const,
      title: one.name,
      about: kind?.title,
      more: `connect ${kind?.title ?? ""}`,
      run: () => go("sources", "connections", "open", one.id),
    };
  });
  const taken = new Set(own.map((one) => kindOf(one.of, "kind" in one ? String(one.kind) : "")?.for));
  const free = kinds
    .filter((kind) => !kind.one || !taken.has(kind.for))
    .map((kind) => ({
      id: `connect:${kind.for}`,
      kind: "Connection" as const,
      title: `Connect ${kind.title}`,
      run: () => go("sources", "connections", "add", kind.for),
    }));
  return [...there, ...free];
}

const valuesOf = (around: Around): Thing[] =>
  around.known.map((value) => ({
    id: `value:${value.id}`,
    kind: "Value" as const,
    title: value.label,
    about: around.sources.find(({ id }) => id === value.source)?.title,
    more: `${value.id} ${value.given ?? ""}`,
    run: () => go("sources", "values", "open", value.id),
  }));

const help = (): Thing[] =>
  articles.map(({ id, title, headings }) => ({
    id: `help:${id}`,
    kind: "Help",
    title,
    more: headings.join(" "),
    run: () => openHelp(id),
  }));

export function allThings(
  around: Around | undefined,
  kinds: readonly WireConnectionKind[],
  shortcuts: () => void,
  now: readonly Thing[] = [],
): Thing[] {
  const always = [...things(shortcuts), ...now, ...places(), ...help()];
  if (!around) return always;
  return [
    ...always,
    ...(isEditor ? [] : [...connectionsOf(around, kinds), ...valuesOf(around)]),
    ...screensOf(around),
    ...widgetsOf(around).map((one) => ({
      id: `widget:${one.name}`,
      kind: "Widget" as const,
      title: one.title,
      about: one.kind,
      run: () => go("widgets", "open", one.name),
    })),
    ...themesOf(around),
  ];
}

// A screen as the engine wants it, put together here from what the server lists: a drag can't wait for an answer.
import { useEffect, useMemo, useRef, useState, useSyncExternalStore } from "react";
import type { Drawn } from "../../engine/source.ts";
import type { Screen, Theme, ThemeChanges, Widget, WireOwnScreen } from "../../formats/types.ts";
import { files } from "../files/use.ts";
import { ask } from "../server.ts";
import { AGAIN, type Around, isAway, type Named, type Part, useAround } from "./around.ts";
import { withExamplesKnown } from "./examples.ts";

/** In Edit any value can be asked for, whatever the screen names now: a name of so many parts, each of them anything. */
const EVERYTHING = Array.from({ length: 12 }, (_, i) =>
  Array(i + 1)
    .fill("*")
    .join("."),
);

/** What the display itself says of how it is drawn: see the settings of a display. */
export type AsDisplay = WireOwnScreen["display"];

/** What something is drawn for that is on no screen, or while the user has none yet. */
export const BARE: Screen = {
  format: 1,
  title: "A screen",
  size: { width: 1280, height: 720 },
  grid: { columns: 12, rows: 12, gap: 8, pad: 8 },
  theme: "sidegrid/classic",
  pages: [{ id: "one", title: "Page", cards: [] }],
};

function widgetsOf({ pages, pinned = [] }: Screen): string[] {
  const cards = [...pages.flatMap((page) => page.cards), ...pinned, ...pinned.flatMap(({ rail = [] }) => rail)];
  return [...new Set(cards.flatMap((one) => ("widget" in one && one.widget ? [one.widget] : [])))];
}

function themesOf({ theme, pages }: Screen): string[] {
  const all = [theme, ...pages.flatMap((page) => page.theme ?? [])];
  return [...new Set(all.map((choice) => (typeof choice === "string" ? choice : choice.use)))];
}

/** What the user changed in these themes, also what isn't saved yet. Undefined until it is known. */
function useChanges(themes: string[]): WireOwnScreen["changes"] | undefined {
  const names = themes.join(" ");
  const all = useMemo(() => {
    const docs = (names ? names.split(" ") : []).map((theme) => ({
      theme,
      file: files.open("changes", theme, { format: 1, theme }),
    }));
    let last: { of: (ThemeChanges | undefined)[]; changes: WireOwnScreen["changes"] | undefined } | undefined;
    return {
      listen(call: () => void) {
        const ends = docs.map(({ file }) => file.listen(call));
        return () => {
          for (const end of ends) end();
        };
      },
      get() {
        const states = docs.map(({ file }) => file.state());
        const of = states.map(({ doc }) => doc);
        if (last?.changes && of.every((doc, i) => doc === last?.of[i])) return last.changes;
        const isKnown = states.every(({ doc, is }) => doc || (is !== "reading" && is !== "gone" && is !== "waiting"));
        const found = docs.flatMap(({ theme }, i) => (of[i] ? [[theme, of[i]]] : []));
        last = { of, changes: isKnown ? Object.fromEntries(found) : undefined };
        return last.changes;
      },
    };
  }, [names]);
  return useSyncExternalStore(all.listen, all.get);
}

/**
 * The script that was read for a widget, as it was then. Empty: there is none, and the card says so. `isLost`: the server couldn't say, so
 * it is the one from before, and is asked for again.
 */
const scripts = new Map<string, { of: Part<unknown>; text: string; isLost: boolean }>();

async function readScript(name: string, of: Part<unknown>) {
  const answer = await ask(`${of.at ?? "/api"}/widgets/${name}/view.js`).catch(() => undefined);
  const text = isAway(answer) ? undefined : answer.ok ? await answer.text().catch(() => undefined) : "";
  scripts.set(name, { of, text: text ?? scripts.get(name)?.text ?? "", isLost: text === undefined });
}

/**
 * Undefined until the scripts of these widgets are there. Those that aren't are asked for. Then the names of those that the server couldn't
 * say, so it is something else when one of them comes.
 */
function useScripts(around: Around | undefined, widgets: string[]): string | undefined {
  const [times, again] = useState(0);
  const wanted = widgets.flatMap((name) => {
    const part = around?.widgets.get(name);
    return around?.scripts && part?.doc?.script ? [{ name, part }] : [];
  });
  const missing = wanted.filter(({ name, part }) => scripts.get(name)?.of !== part);
  const lost = wanted.filter(({ name }) => scripts.get(name)?.isLost);
  const lostNames = lost.map(({ name }) => name).join(" ");
  const lacks = missing.map(({ name, part }) => `${name} ${JSON.stringify(part.files)}`).join();
  // biome-ignore lint/correctness/useExhaustiveDependencies: `lacks` and `lostNames` say all of it, and each time is another try.
  useEffect(() => {
    const asked = missing.length > 0 ? missing : lost;
    if (asked.length === 0) return;
    let isOver = false;
    const read = async () => {
      await Promise.all(asked.map(({ name, part }) => readScript(name, part)));
      if (!isOver) again((count) => count + 1);
    };
    const timer = setTimeout(read, missing.length > 0 ? 0 : AGAIN);
    return () => {
      isOver = true;
      clearTimeout(timer);
    };
  }, [lacks, lostNames, times]);
  return missing.length === 0 ? lostNames : undefined;
}

/** Another word for each theme that is another one, also when only a file beside it is. */
const words = new WeakMap<Part<unknown>, string>();
let count = 0;
function versionOf(part: Part<unknown>, runs: boolean): string {
  const word = words.get(part) ?? String(++count);
  words.set(part, word);
  return runs ? word : `${word}-still`;
}

/** What there is by each of these names. */
const pick = <T>(names: string[], from: (name: string) => T | undefined): Record<string, T> =>
  Object.fromEntries(
    names.flatMap((name) => {
      const one = from(name);
      return one === undefined ? [] : [[name, one]];
    }),
  );

/** What isn't among what there is, and is drawn all the same. */
export interface Tried {
  widgets: Named<Widget>;
  themes: Named<Theme>;
}

/** All there is, and with it what is only tried. */
function useAllWith(tried: Tried | undefined): Around | undefined {
  const around = useAround();
  return useMemo(() => {
    if (!around || !tried) return around;
    const widgets = new Map([...around.widgets, ...tried.widgets]);
    return { ...around, widgets, themes: new Map([...around.themes, ...tried.themes]) };
  }, [around, tried]);
}

/**
 * Undefined until all of it is there. Another object only when something of it is: so nothing is drawn again for what the screen doesn't
 * show. `display` and `tried` have to be the same object each time.
 */
export function useDrawn(screen: Screen | undefined, display: AsDisplay, tried?: Tried): Drawn | undefined {
  const around = useAllWith(tried);
  const [widgets, themes] = useMemo(() => (screen ? [widgetsOf(screen), themesOf(screen)] : [[], []]), [screen]);
  const changes = useChanges(themes);
  const lostScripts = useScripts(around, widgets);
  const last = useRef<Drawn>(undefined);
  const { widgets: allWidgets, themes: allThemes, scripts: runs, lacks: unused } = around ?? {};
  const { commands, connections, known, units } = around ?? {};
  const now = useMemo((): Drawn | undefined => {
    if (!screen || !allWidgets || !allThemes || !changes || !units || !known || lostScripts === undefined)
      return undefined;
    const used = [...widgets.filter((name) => !allWidgets.get(name)?.doc), ...themes.filter((t) => !allThemes.has(t))];
    const packages = used.map((name) => name.split("/")[0]).filter((id) => id.includes("."));
    const installed = new Set([...allWidgets.keys(), ...allThemes.keys()].map((name) => name.split("/")[0]));
    const own: WireOwnScreen = {
      version: "",
      display,
      screen,
      widgets: pick(widgets, (name) => allWidgets.get(name)?.doc),
      scripts: runs ? pick(widgets, (name) => scripts.get(name)?.text || undefined) : undefined,
      themes: pick(themes, (name) => {
        const theme = allThemes.get(name);
        return theme && versionOf(theme, runs === true);
      }),
      changes,
      gone: used,
      lacks: pick(packages, (id) => unused?.[id] ?? (installed.has(id) ? undefined : "missing")),
      values: EVERYTHING,
      connections,
      commands,
      units,
    };
    return { own, known: withExamplesKnown(known), units };
  }, [
    screen,
    display,
    widgets,
    themes,
    changes,
    lostScripts,
    allWidgets,
    allThemes,
    runs,
    unused,
    commands,
    connections,
    known,
    units,
  ]);
  // What is on its way for a change, such as the script of a widget that came, takes nothing away meanwhile.
  if (now) last.current = now;
  return last.current;
}

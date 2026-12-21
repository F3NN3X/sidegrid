// The themes a picture can be drawn in, as the server gives them: those that come with Sidegrid, and the ones the checker is tried on. Their
// drawings are as they were written, since they are files of this repository.
import type { ThemeAsked } from "../engine/source";
import type { Theme, WireTheme } from "../formats/types";

type Files<T> = Record<string, T>;
const texts: Files<string> = {
  ...import.meta.glob("../../builtin/themes/*/{theme.json,{drawings,icons}/*.svg,effects/*.js}", {
    eager: true,
    query: "?raw",
    import: "default",
  }),
  ...import.meta.glob(
    "../../crates/sidegrid-formats/tests/fixtures/packages/f3nn3x.{anime,cyberspec}/themes/*/{theme.json,{drawings,icons}/*.svg,effects/*.js}",
    { eager: true, query: "?raw", import: "default" },
  ),
};
const addresses: Files<string> = import.meta.glob(
  "../../crates/sidegrid-formats/tests/fixtures/packages/f3nn3x.{anime,cyberspec}/themes/*/{fonts/*.woff2,images/*}",
  { eager: true, query: "?url", import: "default" },
);

/** sidegrid/classic drawings/gauge.svg */
function partsOf(path: string): [theme: string, file: string] {
  const [, own, theme, file] = /(?:packages\/([^/]+)\/)?themes\/([^/]+)\/(.+)$/.exec(path) as unknown as string[];
  return [`${own ?? "sidegrid"}/${theme}`, file];
}
const of = (all: Files<string>, theme: string) =>
  Object.entries(all).flatMap(([path, value]): [string, string][] => {
    const [name, file] = partsOf(path);
    return name === theme ? [[file, value]] : [];
  });

export const themes = [...new Set(Object.keys(texts).map((path) => partsOf(path)[0]))];

/** With a value for each option in the place of its name. */
function filled(text: string, { palette, options }: ThemeAsked): Theme {
  const theme = JSON.parse(text) as Theme;
  const own = Object.fromEntries((theme.options ?? []).map((option) => [option.id, option.default]));
  const all = { ...own, ...theme.palettes?.find(({ id }) => id === palette)?.values, ...options };
  return JSON.parse(text, (_, value) => {
    if (typeof value !== "string") return value;
    const whole = /^\{([a-z0-9-]+)\}$/.exec(value)?.[1];
    if (whole && Object.hasOwn(all, whole)) return all[whole];
    return value.replace(/\{([a-z0-9-]+)\}/g, (found, id) => (Object.hasOwn(all, id) ? String(all[id]) : found));
  });
}

export async function themeOf(asked: ThemeAsked): Promise<WireTheme | undefined> {
  const files = of(texts, asked.use);
  const text = files.find(([file]) => file === "theme.json")?.[1];
  if (!text) return undefined;
  const folder = (name: string, all: [string, string][]) =>
    all.flatMap(([file, value]): [string, string][] =>
      file.startsWith(name) ? [[file.slice(name.length), value]] : [],
    );
  const drawn = (name: string) =>
    Object.fromEntries(folder(name, files).map(([file, value]) => [file.replace(".svg", ""), value]));
  const names = (name: string) => folder(name, of(addresses, asked.use)).map(([file]) => file);
  return {
    version: "1",
    theme: filled(text, asked),
    options: {},
    drawings: drawn("drawings/"),
    icons: drawn("icons/"),
    effects: Object.fromEntries(folder("effects/", files)),
    fonts: names("fonts/"),
    images: names("images/"),
    left: [],
  };
}

export async function themeFile({ use }: Pick<ThemeAsked, "use">, file: string): Promise<Blob | undefined> {
  const address = of(addresses, use).find(([name]) => name === file)?.[1];
  return address === undefined ? undefined : (await fetch(address)).blob();
}

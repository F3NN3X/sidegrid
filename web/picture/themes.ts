// The themes a picture can be drawn in, as the server gives them: tools/picture.mjs has the checker write them.
import worn from "virtual:worn";
import { own } from "../engine/own";
import type { ThemeAsked } from "../engine/source";
import type { WireTheme } from "../formats/types";

const addresses: Record<string, string> = import.meta.glob(
  "../../crates/sidegrid-formats/tests/fixtures/packages/f3nn3x.{anime,cyberspec,everything}/themes/*/{fonts/*.woff2,images/*}",
  { eager: true, query: "?url", import: "default" },
);
/** Of a file of a theme: the theme, and its name there. */
const partsOf = (path: string) => /packages\/([^/]+)\/themes\/([^/]+)\/(.+)$/.exec(path)?.slice(1) ?? [];

export const themes = Object.keys(worn);

export async function themeOf({ use, palette = "" }: ThemeAsked): Promise<WireTheme | undefined> {
  const all = own(worn, use);
  return all && (own(all, palette) ?? all[""]);
}

export async function themeFile({ use }: Pick<ThemeAsked, "use">, file: string): Promise<Blob | undefined> {
  const found = Object.entries(addresses).find(([path]) => {
    const [from, theme, name] = partsOf(path);
    return `${from}/${theme}` === use && name === file;
  });
  return found ? (await fetch(found[1])).blob() : undefined;
}

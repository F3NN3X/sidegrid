// The themes a picture can be drawn in, as the server gives them: tools/picture.mjs has the checker write them for the tests, and the command
// `sidegrid picture` gives its own.
import worn, { files } from "virtual:worn";
import { own } from "../engine/own";
import type { Source, ThemeAsked } from "../engine/source";
import { chosenOf, fileOf, given } from "./given";

const all = { ...worn, ...given?.themes };

export const themes = ["sidegrid/classic", ...Object.keys(all)];

export async function themeOf(asked: ThemeAsked): ReturnType<Source["theme"]> {
  const palettes = own(all, asked.use);
  return chosenOf(asked) ?? (palettes && (own(palettes, asked.palette ?? "") ?? palettes[""]));
}

export async function themeFile({ use }: Pick<ThemeAsked, "use">, file: string): Promise<Blob | undefined> {
  const address = own(files, `${use}/${file}`);
  return address === undefined ? fileOf(`${use}/${file}`) : (await fetch(address)).blob();
}

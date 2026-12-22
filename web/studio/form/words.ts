// What an action does and where a picture is from, in words: until there is something to choose them with, a form says what is there.
import { own } from "../../engine/own.ts";
import type { Actions } from "../../formats/types.ts";
import type { FormAround } from "./around.tsx";

const SHORT: Record<string, string> = { cpu: "CPU", gpu: "GPU", usb: "USB", wifi: "Wi-Fi", prev: "Previous" };
/** An id where there is no name: `volume-up` is Volume up. */
export const inWords = (id: string) =>
  own(SHORT, id) ?? `${id.charAt(0).toUpperCase()}${id.slice(1).replaceAll("-", " ")}`;

type One = Exclude<Actions, string | unknown[]>;

function doneBy(action: One, { pages, commands, names }: FormAround): string {
  if ("page" in action) return `opens ${pages.find(({ id }) => id === action.page)?.title ?? action.page}`;
  if ("screen" in action) return `shows the screen ${action.screen}`;
  if ("keys" in action) return `opens ${action.keys.length} more ${action.keys.length === 1 ? "key" : "keys"}`;
  if ("do" in action) return `does “${commands[names.command(action.do) ?? action.do]?.title ?? action.do}”`;
  return "changes what the widget shows";
}

export function actionInWords(actions: Actions, around: FormAround): string {
  if (typeof actions === "string") return `As ${actions} says`;
  const words = [actions].flat().map((one) => doneBy(one as One, around));
  const all = words.length > 3 ? [...words.slice(0, 2), `${words.length - 2} more things`] : words;
  const said = all.join(", then ");
  return `${said.charAt(0).toUpperCase()}${said.slice(1)}`;
}

/** What a picture can be, as schemas/picture.schema.json has it. */
const PICTURE = /^(files\/[^/\\:]+|mine\/[^/\\:]+|https?:\/\/\S+|[^/\\:\s{}]*\{[^{}\s]+\}[^/\\:\s{}]*)$/;
export const isPicture = (text: string) => PICTURE.test(text);

export function pictureInWords(picture: string, nameOf: (value: string) => string): string {
  const file = picture.slice(picture.indexOf("/") + 1);
  if (picture.startsWith("files/")) return `${file}, beside this screen`;
  if (picture.startsWith("mine/")) return `${file}, from your library`;
  const value = /\{([^{}]+)\}/.exec(picture)?.[1];
  return value ? `Follows the value ${nameOf(value)}` : "From the internet";
}

// What an action does and where a picture is from, in words.
import { own } from "../../engine/own.ts";
import type { Actions } from "../../formats/types.ts";
import { BACK, commandOf, ON, RUN, SCENE, STOP } from "../pick/action/steps.ts";
import { calledBy, PROGRAM, START } from "../pick/program/list.ts";
import type { FormAround } from "./around.tsx";

const SHORT: Record<string, string> = { cpu: "CPU", gpu: "GPU", usb: "USB", wifi: "Wi-Fi", prev: "Previous" };
/** An id where there is no name: `volume-up` is Volume up. */
export const inWords = (id: string) =>
  own(SHORT, id) ?? `${id.charAt(0).toUpperCase()}${id.slice(1).replaceAll("-", " ")}`;

/** What is done with a scene. */
const WITH_SCENE: Record<string, string> = { [RUN]: "runs", [STOP]: "stops", [BACK]: "goes back from" };

type One = Exclude<Actions, string | unknown[]>;

const quoted = (id: string) => (id.includes("{") ? `the one that ${id.replace(/[{}]/g, "")} says` : undefined);

function doneBy(action: One, { pages, screens, can, names, programs, scenes }: FormAround): string {
  if ("page" in action) {
    const { page } = action;
    const title = quoted(page) ?? pages.find(({ id }) => id === page)?.title;
    return title === undefined ? `references missing page “${page}”` : `opens ${title}`;
  }
  if ("screen" in action) {
    const { screen } = action;
    const title = quoted(screen) ?? screens.get(screen)?.doc?.title;
    return title === undefined ? `references missing screen “${screen}”` : `shows the screen ${title}`;
  }
  if ("keys" in action) return `opens ${action.keys.length} more ${action.keys.length === 1 ? "button" : "buttons"}`;
  if ("full" in action) return "fills the display with this card";
  if ("do" in action) {
    if (action.do === START) {
      const id = String(action.with?.[PROGRAM] ?? "");
      if (id === "") return "requires a program selection";
      return `starts ${programs.get(id) ?? `“${calledBy(id)}”, which isn't allowed`}`;
    }
    const does = own(WITH_SCENE, action.do);
    if (does) {
      const id = String(action.with?.[SCENE] ?? "");
      if (id === "") return "requires a scene selection";
      const title = scenes?.get(id);
      return title === undefined && scenes ? `references missing scene “${id}”` : `${does} the scene ${title ?? id}`;
    }
    const title = commandOf(can, names.command(action.do) ?? action.do)?.command.title;
    if (title === undefined) return `uses unavailable action “${action.do}”`;
    const to = action.with?.[ON];
    // In front, where a narrow row doesn't cut it off.
    return typeof to === "boolean" ? `${to ? "on" : "off"}: “${title}”` : `does “${title}”`;
  }
  return `changes what the widget remembers: ${Object.keys(action.remember).map(inWords).join(", ")}`;
}

export const sentence = (words: string) => `${words.charAt(0).toUpperCase()}${words.slice(1)}`;

const KINDS: Record<string, string> = {
  page: "string",
  screen: "string",
  do: "string",
  keys: "object",
  remember: "object",
  full: "number",
};
/** Whether there are words for it: a newer version can have made it. */
const isKnown = (step: unknown): step is One =>
  typeof step === "object" &&
  step !== null &&
  Object.entries(step).some(
    ([key, value]) => (value || value === 0) && KINDS[key] === typeof value && (key !== "keys" || Array.isArray(value)),
  );

/** `isWhole`: all of it is known here, and nothing more is in it. */
export const stepInWords = (step: unknown, around: FormAround, isWhole = true): string =>
  isKnown(step) ? `${sentence(doneBy(step, around))}${isWhole ? "" : ", and more"}` : "Unsupported version";

export function actionInWords(actions: Actions, around: FormAround): string {
  if (typeof actions === "string") return `As ${actions} says`;
  const words = [actions].flat().map((one) => (isKnown(one) ? doneBy(one, around) : "uses an unsupported action"));
  const all = words.length > 3 ? [...words.slice(0, 2), `${words.length - 2} more actions`] : words;
  return sentence(all.join(", then "));
}

export function pictureInWords(picture: string, nameOf: (value: string) => string): string {
  const file = picture.slice(picture.indexOf("/") + 1);
  if (picture.startsWith("files/")) return `${file}, beside this screen`;
  if (picture.startsWith("mine/")) return `${file}, from your library`;
  const value = /\{([^{}]+)\}/.exec(picture)?.[1];
  return value ? `Follows the value ${nameOf(value)}` : "From the internet";
}

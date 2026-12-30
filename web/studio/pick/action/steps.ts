// What a touch does, as steps that follow each other: what of it can be changed here, and what a change makes of the file. Pure. What
// isn't known here, or lies deeper than it is drawn, stays as it is until all of it is taken away.
import type { Action, Actions, CommandParameter, WirePartCommand } from "../../../formats/types.ts";
import { GONE, isItem, type ListChange } from "../../form/settings.ts";

export type Word = string | number | boolean;
export type Words = Readonly<Record<string, Word>>;
export type Kind = "page" | "screen" | "do" | "keys" | "remember" | "full";
export type Change = (now: Actions | undefined) => Actions | undefined | typeof GONE;

/** What each kind can have in the file. */
const FIELDS: Record<Kind, readonly string[]> = {
  page: ["page"],
  screen: ["screen"],
  do: ["do", "with"],
  keys: ["keys"],
  remember: ["remember"],
  full: ["full"],
};
const KEY = ["title", "icon", "tap"];
/** Keys can open more keys. So deep they are drawn, and what lies under that is only told. */
const DEEPEST = 1;
/** As many as follow each other, and as many keys, as schemas/ has it. */
export const MOST = { steps: 8, keys: 24 };

const isWord = (value: unknown): value is Word => ["string", "number", "boolean"].includes(typeof value);
const areWords = (value: unknown): value is Words => isItem(value) && Object.values(value).every(isWord);
const hasOnly = (value: object, fields: readonly string[]) => Object.keys(value).every((name) => fields.includes(name));

/** Which kind it is. Undefined: it can't be shown here, because of what is in it or because it lies too deep. */
export function kindOf(step: unknown, depth = 0): Kind | undefined {
  if (!isItem(step)) return undefined;
  const kind = (Object.keys(FIELDS) as Kind[]).find((one) => Object.hasOwn(step, one));
  if (!kind || !hasOnly(step, FIELDS[kind])) return undefined;
  if (kind === "keys") return depth < DEEPEST && Array.isArray(step.keys) ? kind : undefined;
  if (kind === "remember") return areWords(step.remember) ? kind : undefined;
  if (kind === "full") return typeof step.full === "number" ? kind : undefined;
  if (kind === "do" && step.with !== undefined && !areWords(step.with)) return undefined;
  return typeof step[kind] === "string" ? kind : undefined;
}

/** Whether a key can be changed here. What it does is looked at by itself. */
export const isKey = (key: unknown): key is { title?: string; icon?: string; tap: Actions } =>
  isItem(key) &&
  hasOnly(key, KEY) &&
  (key.title === undefined || typeof key.title === "string") &&
  (key.icon === undefined || typeof key.icon === "string") &&
  key.tap !== undefined;

/** Undefined: a setting or a field says what it does. */
export const stepsOf = (actions: Actions | undefined): readonly unknown[] | undefined =>
  typeof actions === "string" ? undefined : actions === undefined ? [] : [actions].flat();

/** The actions with their steps changed. One alone stays one, and one in a list stays in it. */
export const changed =
  (change: ListChange): Change =>
  (now) => {
    const steps = stepsOf(now);
    const next = steps && change(steps);
    if (!next || next === GONE) return GONE;
    if (next.length === 0) return undefined;
    return (next.length === 1 && !Array.isArray(now) ? next[0] : next) as Actions;
  };

/** Text that brings what a value is. It is never typed here. */
export const isFilled = (word: unknown) => typeof word === "string" && word.includes("{");

export interface Needs {
  type: "text" | "number" | "bool";
  isOptional: boolean;
  about?: string;
}
export const needsOf = (of: CommandParameter): Needs =>
  typeof of === "string" ? { type: of, isOptional: true } : { ...of, isOptional: of.required !== true };

/** By this a command that turns something over is told what to make of it. */
export const ON = "on";

/** The commands that run a scene, stop it and put back what it changed, and what they are given (http/scenes.rs). */
export const RUN = "scenes.run";
export const STOP = "scenes.stop";
export const BACK = "scenes.back";
export const SCENE = "scene";

/** Only a step of a scene does these, and what each is given (http/scenes.rs). */
export const SET_WALLPAPER = "wallpaper.set";
export const PICTURE = "picture";
export const ARRANGE_MONITORS = "monitors.arrange";
export const ARRANGEMENT = "arrangement";

/** What a word is before somebody says what. */
export const NONE = { text: "", number: 0, bool: false };
/**
 * A number that a command needs can't be left out of the file, and no command says its least. So until somebody says how much it is 1,
 * with which a timer runs, or else what is here: low, and still to be heard or seen.
 */
const LEAST: Readonly<Record<string, number>> = {
  "audio.level value": 10,
  "wavelink.level value": 10,
  "wavelink.send.level value": 10,
  "wavelink.input.gain value": 50,
  "screen.brightness value": 10,
  "openrgb.brightness value": 50,
  // The shortest that Twitch has.
  "twitch.ad seconds": 30,
  // The start of the track.
  "media.seek value": 0,
};
export const startOf = (type: Needs["type"], command: string, key: string): Word =>
  type === "number" ? (LEAST[`${command} ${key}`] ?? 1) : NONE[type];
export const typeOf = (word: Word): Needs["type"] =>
  typeof word === "number" ? "number" : typeof word === "boolean" ? "bool" : "text";

/** Whether a command has this name: of a plugin there is a star in the place of the connection. */
function isNamed({ name }: WirePartCommand, wanted: string): boolean {
  const [parts, others] = [name.split("."), wanted.split(".")];
  return parts.length === others.length && parts.every((part, i) => part === "*" || part === others[i]);
}
export const commandOf = (can: readonly WirePartCommand[], name: string) => can.find((one) => isNamed(one, name));

/** One thing that a command is given. */
export interface Given {
  key: string;
  /** Undefined: the command doesn't ask for it. */
  needs?: Needs;
  /** Nobody knows the command now, so nobody can say what it needs: it is only shown. */
  isFixed: boolean;
}

/** All that a command needs, and what the file gives it beside that. */
export function givenTo(about: Pick<WirePartCommand, "command"> | undefined, words: Words = {}): Given[] {
  const needs = about?.command.with ?? {};
  return [...new Set([...Object.keys(needs), ...Object.keys(words)])].map((key) => ({
    key,
    needs: Object.hasOwn(needs, key) ? needsOf(needs[key]) : undefined,
    isFixed: !about,
  }));
}

/**
 * A command with what it needs, as far as that isn't known yet. What the one before it needed too is taken over, unless nobody had said
 * it.
 */
export function begin(
  name: string,
  { command }: Pick<WirePartCommand, "command">,
  before?: { do: string; with?: Words },
): Action {
  const needs = Object.entries(command.with ?? {}).map(([key, of]): [string, Needs] => [key, needsOf(of)]);
  const words = needs.flatMap(([key, { type, isOptional }]): [string, Word][] => {
    const had = before?.with?.[key];
    const isSaid = before && had !== undefined && had !== startOf(typeOf(had), before.do, key);
    if (isSaid && (isFilled(had) || typeOf(had) === type)) return [[key, had]];
    return isOptional ? [] : [[key, startOf(type, name, key)]];
  });
  return { do: name, ...(words.length > 0 && { with: Object.fromEntries(words) }) };
}

/** One of its words is another. Undefined: it isn't said any more. */
export function withWord(step: { do: string; with?: Words }, key: string, word: Word | undefined): Action {
  const { with: before = {}, ...rest } = step;
  const { [key]: _, ...others } = before;
  const words = word === undefined ? others : { ...before, [key]: word };
  return Object.keys(words).length > 0 ? { ...rest, with: words } : rest;
}

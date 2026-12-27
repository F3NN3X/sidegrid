import type { ElementCommon, StateWord } from "../../formats/types";
import { roleOf } from "../values/reading";

/** Whether a word for a state says that something is the matter. */
export const isLoud = (word: string) => word === "warning" || word === "danger";

/** The role that what a widget says gives a shape, the pressing words first. Undefined: that of its value. */
export function givenRole(given: StateWord[]): string | undefined {
  const word = given.find(isLoud) ?? given.find((one) => one === "up" || one === "down");
  return word && roleOf(word);
}

/** The last part of a value's name, for a value that nobody gave a name: item.level is "Level". */
export const lastWord = (name: string) => {
  const word = name.split(".").at(-1) ?? name;
  return word.charAt(0).toUpperCase() + word.slice(1);
};

/**
 * What one reads as one sign can be several of them, such as a flag, or a letter with its accent. A browser that is too old to know gives
 * the first of them.
 */
const firstOf = (word: string) => {
  const [sign = ""] = word;
  if (typeof Intl.Segmenter !== "function") return sign;
  for (const { segment } of new Intl.Segmenter().segment(word)) return segment;
  return sign;
};

/** Of a name, the first letters of its first two words. */
export const lettersOf = (name: string) => name.trim().split(/\s+/).slice(0, 2).map(firstOf).join("").toUpperCase();

/** Says where an element stands in its widget's file, for whoever changes it there. On a display nobody asks. */
export const marks: { of?: (spec: object) => string } = {};

/** What the outermost node of every element has: its share of the room, and when it goes. */
export const common = (spec: ElementCommon) => ({
  "data-drop": spec.drop,
  "data-at": marks.of?.(spec),
  style: spec.grow ? { flexGrow: spec.grow, flexShrink: 1, flexBasis: 0 } : undefined,
});

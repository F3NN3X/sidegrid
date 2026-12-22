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

/** What the outermost node of every element has: its share of the room, and when it goes. */
export const common = ({ drop, grow }: ElementCommon) => ({
  "data-drop": drop,
  style: grow ? { flexGrow: grow, flexShrink: 1, flexBasis: 0 } : undefined,
});

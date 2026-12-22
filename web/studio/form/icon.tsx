import icons from "virtual:icons";
import { createElement } from "react";
import type { AnyIcon } from "../../formats/types.ts";
import { Choice } from "../../ui/choice.tsx";
import { Draft } from "./draft.tsx";
import styles from "./icon.module.css";
import { inWords } from "./words.ts";

const NAMES = Object.keys(icons)
  .sort()
  .map((name) => ({ value: name, title: inWords(name) }));
const LETTERS = "letters:";
const MOST_LETTERS = 3;

function Drawn({ name }: { name: string }) {
  const shapes = Object.hasOwn(icons, name) ? icons[name] : undefined;
  if (!shapes) return null;
  return (
    <svg className={styles.icon} viewBox="0 0 24 24" aria-hidden="true">
      {shapes.map(([tag, attributes]) => createElement(tag, { ...attributes, key: JSON.stringify(attributes) }))}
    </svg>
  );
}

interface Props {
  /** Empty: none. */
  value: AnyIcon | "";
  /** What it is called when there is none. */
  none: string;
  /** What the first letters are taken from. Left out: it can't have letters. */
  letters?: string;
  onValue: (value: AnyIcon | "", isTyped?: boolean) => void;
}

/** One of the icons that come with Sidegrid, from a list. A picture that is there stays until another is chosen. */
export function IconChoice({ value, none, letters, onValue }: Props) {
  const own = typeof value === "string" ? value : LETTERS;
  const isPicture = own !== "" && own !== LETTERS && !Object.hasOwn(icons, own);
  const options = [
    { value: "", title: none },
    ...(isPicture ? [{ value: own, title: `The picture ${own.slice(own.lastIndexOf("/") + 1)}` }] : []),
    ...(letters !== undefined || own === LETTERS ? [{ value: LETTERS, title: "Letters" }] : []),
    ...NAMES,
  ];
  const first = [...(letters ?? "").replace(/\s/g, "")].slice(0, 2).join("").toUpperCase() || "A";
  return (
    <div className={styles.choice}>
      <Drawn name={own} />
      <Choice
        value={own}
        options={options}
        onChange={({ target }) => onValue(target.value === LETTERS ? { letters: first } : (target.value as AnyIcon))}
      />
      {typeof value === "object" && (
        <span className={styles.letters}>
          <Draft
            id={undefined}
            aria-label="Letters"
            maxLength={MOST_LETTERS}
            value={value.letters}
            wrong={(typed) => (typed.trim() ? undefined : "At least one.")}
            onValue={(typed) => onValue({ letters: typed }, true)}
          />
        </span>
      )}
    </div>
  );
}

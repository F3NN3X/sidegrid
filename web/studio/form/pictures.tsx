import { type ComponentProps, type CSSProperties, type KeyboardEvent, useRef, useState } from "react";
import type { Screen } from "../../formats/types.ts";
import { Button } from "../../ui/button.tsx";
import { Small } from "../draw/small.tsx";
import styles from "./pictures.module.css";

export interface Drawn {
  /** Empty: none of the others. */
  id: string;
  title: string;
  /** What is drawn: the same object as long as nothing of it is another. */
  screen: Screen;
  /** What lies over it. The same object as long as it is the same. */
  says?: ComponentProps<typeof Small>["says"];
}

interface Props {
  label: string;
  /** Files beside a screen are found by its name, such as `mine/desk`. */
  name: string;
  options: readonly Drawn[];
  /** Undefined: it is none of these. */
  value: string | undefined;
  onValue: (id: string) => void;
  /** They are what the place is for, so all of them are there from the start. */
  isWhole?: boolean;
  /** What counts can be anywhere on it, such as an alert: none is cut off, and they are larger for it. */
  isUncut?: boolean;
  /** What each value is, for pictures with made-up values. The same object as long as they are the same. Left out: the values of now. */
  known?: ComponentProps<typeof Small>["known"];
}

/** So many times as wide as high, and it has a line of its own. */
const WIDE = 3.6;
/** One that is smaller than so many times its size shows its beginning instead: nothing of it could be told apart. */
const [LEAST, LEAST_WIDE] = [0.16, 0.5];
/** In px. A high one is narrower than there is room for. */
const HIGHEST = 150;
/** More than so many push away what comes after them, so the others wait until somebody asks. */
const [MANY, MANY_WIDE] = [6, 3];

/** One of several, each as a small live picture of what it makes. */
export function Pictures({ label, name, options, value, onValue, isWhole = false, isUncut = false, known }: Props) {
  const box = useRef<HTMLDivElement>(null);
  const [hasAll, setAll] = useState(false);
  const { width = 1, height = 1 } = options[0]?.screen.size ?? {};
  const isWide = !isUncut && width / height > WIDE;
  const many = isWide ? MANY_WIDE : MANY;
  const isShort = !hasAll && !isWhole && options.length > many + 1;
  const shown = isShort ? options.filter(({ id }, i) => i < many || id === value) : options;
  const first = shown.find(({ id }) => id === value) ?? shown[0];
  const onKeyDown = (event: KeyboardEvent) => {
    const steps = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[event.key];
    if (!steps) return;
    event.preventDefault();
    const at = shown.findIndex(({ id }) => id === (event.target as HTMLElement).dataset.id);
    const to = (at + steps + shown.length) % shown.length;
    onValue(shown[to].id);
    (box.current?.children[to] as HTMLElement | undefined)?.focus();
  };
  const least = isUncut ? 0 : width * (isWide ? LEAST_WIDE : LEAST);
  const size = { "--least": `${least}px`, "--most": `${(HIGHEST * width) / height}px` } as CSSProperties;
  return (
    <>
      <div
        ref={box}
        role="radiogroup"
        aria-label={label}
        className={[styles.pictures, isWide && styles.wide, isUncut && styles.uncut].filter(Boolean).join(" ")}
        style={size}
        onKeyDown={onKeyDown}
      >
        {shown.map((one) => (
          // biome-ignore lint/a11y/useSemanticElements: a radio button of the browser can't have a picture in it.
          <button
            key={one.id}
            type="button"
            role="radio"
            aria-checked={one.id === value}
            tabIndex={one === first ? 0 : -1}
            data-id={one.id}
            onClick={() => one.id !== value && onValue(one.id)}
          >
            <span>
              <span>
                <Small name={name} screen={one.screen} says={one.says} known={known} />
              </span>
            </span>
            <b>{one.title}</b>
          </button>
        ))}
      </div>
      {isShort && (
        <Button
          kind="bare"
          onClick={() => {
            setAll(true);
            // The button goes, and the keys go on at the pictures.
            box.current?.querySelector<HTMLElement>('[tabindex="0"]')?.focus();
          }}
        >
          {`Show ${options.length - shown.length} more`}
        </Button>
      )}
    </>
  );
}

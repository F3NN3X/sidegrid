import { type KeyboardEvent, useRef } from "react";
import { type Palette, resolve } from "../../engine/theme/colors.ts";
import { recolored } from "../../engine/theme/whole.ts";
import type { Theme, ThemeChanges } from "../../formats/types.ts";
import styles from "./palettes.module.css";

interface Props {
  theme: Theme;
  changes: ThemeChanges | undefined;
  /** Undefined: the standard one. */
  value: string | undefined;
  onValue: (palette: string | undefined) => void;
}

/** What a palette is known by. */
const SHOWN = ["screen", "card", "text", "accent"];

/** Undefined when the theme says no colours that can be drawn. */
function colorsOf({ colors }: Theme, more: Theme["colors"] | undefined, mine: Theme["colors"] = {}) {
  try {
    return resolve(recolored({ ...colors, ...more }, mine).colors);
  } catch {
    return undefined;
  }
}

/** The palettes of a theme as colours, with those the user changed. */
export function Palettes({ theme, changes, value, onValue }: Props) {
  const box = useRef<HTMLDivElement>(null);
  const { palettes = [], palette: name } = theme;
  const title = name ? `${name.charAt(0).toUpperCase()}${name.slice(1).replaceAll("-", " ")}` : "Standard";
  const all: { id: string; title: string; colors?: Palette }[] = [
    { id: "", title, colors: colorsOf(theme, undefined, changes?.colors?.[""]) },
    ...palettes.map((one) => ({
      id: one.id,
      title: one.title,
      colors: colorsOf(theme, one.colors, changes?.colors?.[one.id]),
    })),
  ];
  const now = all.some(({ id }) => id === value) ? value : "";
  const onKeyDown = (event: KeyboardEvent) => {
    const steps = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[event.key];
    if (!steps) return;
    event.preventDefault();
    const to = (all.findIndex(({ id }) => id === now) + steps + all.length) % all.length;
    onValue(all[to]?.id || undefined);
    (box.current?.children[to] as HTMLElement | undefined)?.focus();
  };
  return (
    <div ref={box} role="radiogroup" aria-label="Palette" className={styles.palettes} onKeyDown={onKeyDown}>
      {all.map(({ id, title, colors }) => (
        // biome-ignore lint/a11y/useSemanticElements: a radio button of the browser can't have colours in it.
        <button
          key={id}
          type="button"
          role="radio"
          aria-checked={id === now}
          tabIndex={id === now ? 0 : -1}
          onClick={() => id !== now && onValue(id || undefined)}
        >
          <span aria-hidden="true">
            {SHOWN.map((role) => (
              <i key={role} style={{ background: colors?.[role] }} />
            ))}
          </span>
          <b>{title}</b>
        </button>
      ))}
    </div>
  );
}

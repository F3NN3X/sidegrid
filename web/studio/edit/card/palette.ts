import { useEffect, useMemo, useState } from "react";
import classic from "../../../../builtin/themes/classic/theme.json";
import type { Palette } from "../../../engine/theme/colors.ts";
import { wholeOf } from "../../../engine/theme/whole.ts";
import type { Theme, ThemeChanges, WireTheme } from "../../../formats/types.ts";
import { sourceOf } from "../../draw/source.ts";
import type { Editing } from "../editing.ts";

const CLASSIC = "sidegrid/classic";

/** The colours the page wears, by role: those a card has as long as nobody gives it others. Undefined until they are known. */
export function usePalette({ screen, page, drawn }: Editing): Palette | undefined {
  const choice = page.theme ?? screen.theme;
  const { use, palette, options } = typeof choice === "string" ? { use: choice } : choice;
  const { themes, changes } = drawn.own;
  const version = themes[use];
  const asked = JSON.stringify({ use, version, palette, options });
  const [theme, setTheme] = useState<{ of: string; is: WireTheme }>();
  useEffect(() => {
    if (use === CLASSIC) return;
    let isOver = false;
    // One that can't be asked for has no colours to show, and the page itself asks again.
    sourceOf("mine")
      .theme(JSON.parse(asked))
      .then((is) => !isOver && is && "theme" in is && setTheme({ of: asked, is }))
      .catch(() => {});
    return () => {
      isOver = true;
    };
  }, [asked, use]);
  const changed = (changes as Record<string, ThemeChanges>)[use];
  return useMemo(() => {
    const worn = theme?.of === asked ? theme.is : undefined;
    if (use !== CLASSIC && !worn) return undefined;
    return wholeOf({ classic: classic as unknown as Theme, theme: worn, palette, changes: changed }).palette;
  }, [theme, asked, use, palette, changed]);
}

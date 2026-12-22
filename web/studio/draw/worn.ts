// What a choice of theme comes to: the theme as a page wears it, with what the user changed in it.
import { useEffect, useMemo, useState } from "react";
import classic from "../../../builtin/themes/classic/theme.json";
import type { Drawn } from "../../engine/source.ts";
import { type Whole, wholeOf } from "../../engine/theme/whole.ts";
import type { Theme, ThemeChanges, ThemeChoice, WireTheme } from "../../formats/types.ts";
import { useFile } from "../files/use.ts";
import { AGAIN } from "./around.ts";
import { sourceOf } from "./source.ts";

const CLASSIC = "sidegrid/classic";

export interface Worn {
  /** With its options filled in. */
  theme: Theme;
  /** What each of its options is now. */
  options: WireTheme["options"];
  whole: Whole;
}

/** Why a theme or a widget of the user's own can't be used, in the server's words. It is asked only for one that is there and has no document. */
export function useMistake(name: string, kind: "themes" | "widgets" = "themes"): string | undefined {
  const { is, why } = useFile(kind, name.slice("mine/".length));
  return is === "broken" ? why : undefined;
}

/** `worn` is undefined until it is known. `why`: no page can wear it, in the server's words, and pages wear Classic instead. */
export function useWorn(choice: ThemeChoice, { own }: Drawn): { worn?: Worn; why?: string } {
  const { use, palette, options } = typeof choice === "string" ? { use: choice } : choice;
  const asked = JSON.stringify({ use, version: own.themes[use], palette, options });
  const [answer, setAnswer] = useState<{ use: string; is: WireTheme | { why: string } }>();
  useEffect(() => {
    if (use === CLASSIC) return;
    let timer: ReturnType<typeof setTimeout>;
    let isOver = false;
    const ask = async () => {
      try {
        const is = await sourceOf("mine").theme(JSON.parse(asked));
        if (!isOver) setAnswer({ use, is: is ?? { why: "This theme isn't there now." } });
      } catch {
        // Nobody could say now.
        if (!isOver) timer = setTimeout(ask, AGAIN);
      }
    };
    void ask();
    return () => {
      isOver = true;
      clearTimeout(timer);
    };
  }, [asked, use]);
  // While another palette or option is on its way, it is the theme as it was.
  const is = answer?.use === use ? answer.is : undefined;
  const changes = (own.changes as Record<string, ThemeChanges>)[use];
  return useMemo(() => {
    const plain = classic as unknown as Theme;
    if (is && "why" in is) return { why: is.why };
    if (use !== CLASSIC && !is) return {};
    try {
      const whole = wholeOf({ classic: plain, theme: is, palette, changes });
      return { worn: { theme: is?.theme ?? plain, options: is?.options ?? {}, whole } };
    } catch (error) {
      return { why: error instanceof Error ? error.message : String(error) };
    }
  }, [is, use, palette, changes]);
}

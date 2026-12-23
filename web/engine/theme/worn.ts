import { useEffect, useLayoutEffect, useMemo, useReducer, useRef } from "react";
import type { Page, ThemeChoice, WireOwnScreen } from "../../formats/types";
import { own as ownOf } from "../own";
import type { Drawn, Source } from "../source";
import { type Outfit, type Wanted, Wardrobe } from "./wardrobe";

/** What a stage shows: a page, and what that wears. */
export interface Scene {
  drawn: Drawn;
  shown?: Page;
  outfit?: Outfit;
}

function wantedOf({ themes, changes, screen, display }: WireOwnScreen, choice: ThemeChoice): Wanted {
  const { use, palette, options } = typeof choice === "string" ? { use: choice } : choice;
  const changed = ownOf(changes, use) as Wanted["changes"];
  return {
    use,
    version: ownOf(themes, use),
    palette,
    options,
    changes: changed,
    font: screen?.font,
    isMatt: display.glow === false || undefined,
  };
}

/**
 * The page that is asked for, in its theme. Until that is there it is the one before, whole: a page is never seen half dressed. When it
 * takes long, the page comes in the theme that is worn already. The themes of the other pages are made ready while there is nothing else
 * to do.
 */
export function useScene(source: Source, drawn: Drawn, page: string | undefined): Scene | undefined {
  const [, again] = useReducer((count: number) => count + 1, 0);
  const wardrobe = useMemo(() => new Wardrobe(source, again), [source]);
  useEffect(() => () => wardrobe.close(), [wardrobe]);
  const last = useRef<Scene>(undefined);
  const { shown, now, later } = useMemo(() => {
    const { own } = drawn;
    const pages = own.screen?.pages ?? [];
    const by = (id: string | undefined) => pages.find((one) => one.id === id);
    // A page that isn't in this screen is of the next one, which is on its way: until then nothing turns.
    const shown = by(page) ?? (page === undefined ? undefined : by(last.current?.shown?.id)) ?? pages[0];
    const wear = (one: Page | undefined) => {
      const choice = one?.theme ?? own.screen?.theme;
      return choice ? wantedOf(own, choice) : undefined;
    };
    const later = pages.filter((one) => one !== shown).flatMap((one) => wear(one) ?? []);
    return { shown, now: wear(shown), later };
  }, [drawn, page]);
  const outfit = now ? wardrobe.outfit(now, last.current?.outfit) : undefined;
  if (outfit || !now) last.current = { drawn, shown, outfit };
  const scene = last.current;
  useLayoutEffect(() => wardrobe.keep(now, later, scene?.outfit?.key));
  return scene;
}

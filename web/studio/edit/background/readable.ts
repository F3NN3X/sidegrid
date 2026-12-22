// Whether the text on a page can be read over what is behind its cards, as far as anybody can tell.
import { useEffect, useMemo, useState } from "react";
import { isClip } from "../../../engine/theme/clip.tsx";
import { canBeRead, canBeReadOver, type Tones, tonesOf } from "../../../engine/theme/ground.ts";
import { Shown, valueIn } from "../../../engine/theme/pictures.ts";
import type { Whole } from "../../../engine/theme/whole.ts";
import type { Card, Screen, ScreenBackground } from "../../../formats/types.ts";
import { sourceOf } from "../../draw/source.ts";
import { useWorn } from "../../draw/worn.ts";
import type { Editing } from "../editing.ts";

/** So much of its own picture a card covers when nobody says, in per cent. */
export const COVERED = 80;

/** Whether it is another picture each moment, or when it wants. */
const changes = (picture: string) => isClip(picture) || valueIn(picture) !== undefined;

/** What a picture is made of. `isKnown` is false until somebody has looked at it. */
function useTones(screen: string, picture: string | undefined): { tones?: Tones; isKnown: boolean } {
  const [found, setFound] = useState<{ of: string; tones?: Tones }>();
  const wanted = picture && !changes(picture) ? picture : undefined;
  useEffect(() => {
    if (!wanted) return;
    let isOver = false;
    const shown = new Shown(sourceOf(screen), (now) => {
      if (now) void tonesOf(now.url).then((tones) => !isOver && setFound({ of: wanted, tones }));
    });
    shown.show(wanted);
    return () => {
      isOver = true;
      shown.end();
    };
  }, [screen, wanted]);
  const isMine = found !== undefined && found.of === picture;
  return { tones: isMine ? found.tones : undefined, isKnown: isMine || !wanted };
}

interface Asked {
  /** Such as `mine/desk`. */
  name: string;
  back: ScreenBackground | undefined;
  cards: readonly Card[];
  all: Screen["cards"];
  whole: Whole | undefined;
}

/** A word where the text of a card can be hard to read. Undefined: it is right, or nobody knows yet. */
export function useHardToRead({ name, back, cards, all, whole }: Asked): string | undefined {
  const { tones, isKnown } = useTones(name, back?.picture);
  return useMemo(() => {
    if (!back || !whole || !isKnown || cards.length === 0) return undefined;
    const solid = ({ surface, opacity = all?.opacity }: Card) =>
      surface === "none" ? 0 : opacity === undefined ? 100 : Math.max(opacity, whole.least);
    if ([...new Set(cards.map(solid))].every((one) => canBeRead(back, whole, tones, one))) return undefined;
    const help = back.picture ? "Make it darker, or the cards more solid." : "Another colour or more solid cards help.";
    return back.picture && changes(back.picture)
      ? `This changes, so nobody can tell whether all text on it can be read. ${help}`
      : `Some text can be hard to read on this. ${help}`;
  }, [back, cards, all, whole, tones, isKnown]);
}

/** The same for a card with a picture of its own behind it. */
export function useHardOnCard({ id, screen, page, drawn }: Editing, { backdrop, surface }: Card): string | undefined {
  const { picture, dim = COVERED } = backdrop ?? {};
  const { tones, isKnown } = useTones(`mine/${id}`, picture);
  const { whole } = useWorn(page.theme ?? screen.theme, drawn).worn ?? {};
  if (!picture || !whole || !isKnown || canBeReadOver(whole, tones, surface === "none" ? 0 : dim)) return undefined;
  return changes(picture)
    ? "This changes, so nobody can tell whether the text on it can be read. Covering more of it helps."
    : "Some text can be hard to read on this. Covering more of it helps.";
}

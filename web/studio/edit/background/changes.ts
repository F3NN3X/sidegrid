// What lies behind the cards of a page, or of the whole screen, and what makes it something else. What isn't changed stays as it is.
import { isClip } from "../../../engine/theme/clip.tsx";
import type { Card, CardBackdrop, Screen, ScreenBackground } from "../../../formats/types.ts";
import type { Change } from "../../files/document.ts";
import { orNone, put } from "../../files/fields.ts";
import { onPage } from "../card/changes.ts";

export type Where = "page" | "screen";
/** `theme`: nothing of its own. What it may have then is a tint over that. */
export type Kind = "theme" | "color" | "gradient" | "picture";

export const kindOf = ({ picture, gradient, color }: ScreenBackground = {}): Kind =>
  picture ? "picture" : gradient ? "gradient" : color ? "color" : "theme";

/** Changes it, wherever it is by then. With nothing left in it there is none. */
export const onBack =
  (where: Where, page: string, change: (back: ScreenBackground) => ScreenBackground): Change<Screen> =>
  (doc) => {
    const next = (now: ScreenBackground | undefined) => orNone(change(now ?? {}));
    if (where === "screen") return put(doc, "background", next(doc.background));
    return onPage(page, (now) => put(now, "background", next(now.background)))(doc);
  };

/** Makes it another kind, wherever it is by then. Where all pages have something, a page that is to be as they are keeps nothing. */
export const turned =
  (where: Where, page: string, kind: Exclude<Kind, "picture">, colors: [string, string]): Change<Screen> =>
  (doc) =>
    onBack(where, page, (now) =>
      where === "page" && kind === "theme" && doc.background ? {} : asKind(now, kind, colors),
    )(doc);

/** Makes it another kind. These two are the colours it begins with when it had none. */
function asKind(
  { color, gradient, tint }: ScreenBackground,
  kind: Exclude<Kind, "picture">,
  [first, second]: [string, string],
): ScreenBackground {
  const rest = tint && { tint };
  if (kind === "color") return { color: color ?? gradient?.from ?? first, ...rest };
  if (kind === "gradient") return { gradient: gradient ?? { from: color ?? first, to: second }, ...rest };
  return { ...rest };
}

/** Of this picture. What stays in view is only right for the one it was said of. */
export const ofPicture = <T extends CardBackdrop | ScreenBackground>(back: T, picture: string): T =>
  picture === back.picture ? back : { ...put(back, "middle", undefined), picture };

/** With this picture. What was said of the one before, and is only right for that, goes with it. */
export function withPicture(back: ScreenBackground, picture: string): ScreenBackground {
  if (picture === back.picture) return back;
  return put(ofPicture(back, picture), "speed", isClip(picture) ? back.speed : undefined);
}

/** The picture behind one card. Without anything of its own the card has none. */
export const onBackdrop = (card: Card, change: (back: CardBackdrop) => CardBackdrop): Card =>
  put(card, "backdrop", orNone(change(card.backdrop ?? {})));

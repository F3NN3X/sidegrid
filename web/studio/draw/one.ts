// A widget by itself, as a screen that is made up for it.
import type { Card, Page, Screen } from "../../formats/types.ts";

/** What cards on this page wear. */
export const wornOn = ({
  screen,
  page,
}: {
  screen: Pick<Screen, "theme" | "cards" | "font">;
  page?: Pick<Page, "theme">;
}): Pick<Screen, "theme" | "cards" | "font"> => ({
  theme: page?.theme ?? screen.theme,
  ...(screen.cards && { cards: screen.cards }),
  ...(screen.font && { font: screen.font }),
});

/** A screen with only this card, so many px large. */
export const oneCard = (worn: ReturnType<typeof wornOn>, card: Card, width: number, height: number): Screen => ({
  format: 1,
  title: "One card",
  size: { width: Math.max(100, Math.round(width)), height: Math.max(100, Math.round(height)) },
  grid: { columns: 1, rows: 1, gap: 0, pad: 0 },
  ...worn,
  pages: [{ id: "one", title: "One", cards: [{ ...card, at: [0, 0, 1, 1] }] }],
});

// What lies over the page: the island, an alert and the dots of the pages. In the theme of the page, like all the rest (S15).
import type { CSSProperties } from "react";
import type { Page, WireAlert, WireIslandShow, WireLiveAsk, WireOwnScreen } from "../../formats/types";
import { area, islandOn, islandSize, type Size, scaleOn } from "../grid/place";
import { Alert } from "./alert";
import { Dots } from "./dots";
import { Island } from "./island";
import type { Reads } from "./scope";

/** What the server says is over the page now. */
export interface Says {
  alert?: WireAlert;
  island?: { hidden: boolean; show?: WireIslandShow };
  /** What coding agents ask on this display. */
  asks?: readonly WireLiveAsk[];
}

/** Between the island and an alert under it, in px of the screen. */
const GAP = 8;
const NONE = {};

export function Over({
  own,
  page,
  size,
  says,
  ...reads
}: Reads & { own: WireOwnScreen; page: Page; size: Size; says: Says }) {
  const { screen, display } = own;
  if (!screen) return null;
  const all = area(screen, size);
  const px = scaleOn(screen, all);
  const spec = says.island?.hidden ? undefined : islandOn(screen, page, display);
  const { edge, thick, offset } = islandSize(spec ?? {});
  const isThere = spec && (spec.idle !== "hidden" || says.island?.show);
  // One that says something can be two lines high.
  const high = says.island?.show ? thick * 1.5 : thick;
  return (
    <div
      className="over"
      data-sharp={display.blur === false ? "" : undefined}
      style={{ ...all, "--px": `${px}px` } as CSSProperties}
    >
      {display.dots === true && <Dots pages={screen.pages} page={page.id} />}
      <Island spec={spec ?? screen.island ?? NONE} show={spec && says.island?.show} px={px} isAway={!spec} {...reads} />
      <Alert alert={says.alert} clear={isThere && edge === "top" ? (high + offset + GAP) * px : 0} {...reads} />
    </div>
  );
}

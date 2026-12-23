// What lies over the page: the island, an alert and the dots of the pages. In the theme of the page, like all the rest (S15).
import type { CSSProperties } from "react";
import type { Page, WireAlert, WireIslandShow, WireLiveAsk, WireOwnScreen } from "../../formats/types";
import { area, islandOn, islandSize, type Size, scaleOn } from "../grid/place";
import { Alert } from "./alert/alert";
import { Dots } from "./dots";
import { Island } from "./island/island";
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
  const island = spec ?? screen.island ?? NONE;
  const place = islandSize(island, all, px);
  const isThere = spec && (spec.idle !== "hidden" || says.island?.show);
  // One that says something can be two lines high, and an alert is open.
  const more = { alert: 2.4, rule: 1.5 };
  const high = place.thick * (says.island?.show ? more[says.island.show.from] : 1);
  return (
    <div
      className="over"
      data-sharp={display.blur === false ? "" : undefined}
      style={{ ...all, "--px": `${px}px` } as CSSProperties}
    >
      {display.dots === true && <Dots pages={screen.pages} page={page.id} />}
      <Island
        spec={island}
        show={spec && says.island?.show}
        size={place}
        isSharp={display.blur === false}
        isCalm={(display.effects ?? "all") !== "all"}
        isAway={!spec}
        {...reads}
      />
      <Alert
        alert={says.alert}
        clear={isThere && place.edge === "top" ? (high + place.offset + GAP) * px : 0}
        {...reads}
      />
    </div>
  );
}

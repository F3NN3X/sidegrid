// What lies over the page: the island, an alert and the dots of the pages. In the theme of the page, like all the rest (S15).
import { type CSSProperties, useSyncExternalStore } from "react";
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

const NONE = {};

export function Over({
  own,
  page,
  size,
  says,
  ...reads
}: Reads & { own: WireOwnScreen; page: Page; size: Size; says: Says }) {
  const { screen, display } = own;
  const { opened } = reads.shared;
  const isAsked = useSyncExternalStore(opened.listen, () => opened.panel !== undefined && "ask" in opened.panel);
  if (!screen) return null;
  const all = area(screen, size);
  const px = scaleOn(screen, all);
  const spec = says.island?.hidden ? undefined : islandOn(screen, page, display);
  const island = spec ?? screen.island ?? NONE;
  const place = islandSize(island, all, px);
  const isCalm = (display.effects ?? "all") !== "all";
  const isUnder = isAsked && says.alert !== undefined;
  return (
    <div
      className="over"
      data-under={isUnder ? "" : undefined}
      data-sharp={display.blur === false ? "" : undefined}
      style={{ ...all, "--px": `${px}px` } as CSSProperties}
    >
      {display.dots === true && <Dots pages={screen.pages} page={page.id} />}
      <Island
        spec={island}
        show={spec && says.island?.show}
        size={place}
        isSharp={display.blur === false}
        isCalm={isCalm}
        isAway={!spec}
        {...reads}
      />
      <Alert alert={says.alert} isCalm={isCalm} isUnder={isUnder} {...reads} />
    </div>
  );
}

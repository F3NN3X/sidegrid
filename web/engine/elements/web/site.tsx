import { useEffect, useRef, useState } from "react";
import type { SiteIs, SiteRefused, Sites } from "../../source";

/** What the card says for how the site is. Nothing: it is there, or will be in a moment. */
export const SITE_SAYS: Partial<Record<SiteIs, string>> = {
  no: "Allow this site in Edit to show it here.",
  failed: "Sidegrid's own browser can't start on this PC.",
  silent: "Can't reach this page. Trying again…",
  elsewhere: "This page goes on at another site. Sign in again in Edit.",
  ended: "This page stopped.",
};
const REFUSED: Record<SiteRefused, string> = {
  window: "This page can't open another window here.",
  download: "This page can't save files here.",
  program: "This page can't start programs here.",
  address: "Link not opened.",
};
/** For where no site is ever kept, such as a tablet or a preview. */
export const ELSEWHERE = "This page uses Sidegrid's own browser, so it's only shown in a display window of the app.";

export interface Kept {
  is: SiteIs;
  /** What it didn't get just now. */
  refused?: string;
  /** Loads it again. Only one that ended has this. */
  again?: () => void;
}

/** How the site of this card is. `off`: there is none now, so nothing is known of it. */
export function useKept(isOn: boolean) {
  const [kept, setKept] = useState<Kept>({ is: "waits" });
  const [wasOn, setWasOn] = useState(isOn);
  if (wasOn !== isOn) {
    setWasOn(isOn);
    setKept({ is: "waits" });
  }
  return [kept, setKept] as const;
}

/** The place of a site that keeps the user signed in. Nothing is drawn here: it is seen through the page. */
export function Site({ sites, told }: { sites: Sites; told: (kept: Kept) => void }) {
  const node = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const { current } = node;
    if (!current) return;
    const again = () => sites.again(current);
    return sites.keep(current, (is, refused) =>
      told({ is, refused: refused && REFUSED[refused], again: is === "ended" ? again : undefined }),
    );
  }, [sites, told]);
  return <div className="site" ref={node} />;
}

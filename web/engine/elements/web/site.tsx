import { useEffect, useRef, useState } from "react";
import type { SiteIs, SiteRefused, Sites } from "../../source";

/** What the card says for how the site is. Nothing: it is there, or will be in a moment. */
export const SITE_SAYS: Partial<Record<SiteIs, string>> = {
  no: "Allow this site in Edit to stay signed in.",
  failed: "This PC can't keep you signed in here.",
  silent: "Can't reach this page. Trying again…",
  elsewhere: "This page goes on at another site. Sign in again in Edit.",
  ended: "This page stopped.",
};
const REFUSED: Record<SiteRefused, string> = {
  window: "This page can't open another window here.",
  download: "This page can't save files here.",
  program: "This page can't start programs here.",
  address: "Links to other sites aren't opened here.",
};
/** For where no site is ever kept, such as a tablet or a preview. */
export const ELSEWHERE = "This page keeps you signed in, so it's only shown in a display window of the Sidegrid app.";

export interface Kept {
  is: SiteIs;
  /** What it didn't get just now. */
  refused?: string;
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
    if (!node.current) return;
    return sites.keep(node.current, (is, refused) => told({ is, refused: refused && REFUSED[refused] }));
  }, [sites, told]);
  return <div className="site" ref={node} />;
}

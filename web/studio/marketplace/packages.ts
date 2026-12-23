// What is installed here, as the server says it.
import { useCallback, useRef, useState } from "react";
import type { WirePackage, WirePackages } from "../../formats/types.ts";
import { useEvery } from "../frame/every.ts";
import { whyNot } from "../frame/open/offer.ts";
import { ask } from "../server.ts";

const EVERY = 5000;

export interface Here {
  /** Undefined until it is known. */
  packages?: WirePackage[];
  /** Why nobody can say what is installed, and whether that is for good. */
  unread?: { say: string; broken: boolean };
  look: () => Promise<void>;
}

export function usePackages(): Here {
  const [packages, setPackages] = useState<WirePackage[]>();
  const [unread, setUnread] = useState<Here["unread"]>();
  const last = useRef(0);
  const look = useCallback(async () => {
    const mine = ++last.current;
    try {
      const answer = await ask("/api/packages");
      const told = answer.ok ? ((await answer.json()) as WirePackages) : await whyNot(answer);
      // Asked for again since: what comes then is newer than this.
      if (mine !== last.current) return;
      if ("packages" in told) {
        setPackages(told.packages);
        setUnread(told.broken === undefined ? undefined : { say: told.broken, broken: true });
      } else {
        setPackages([]);
        setUnread({ say: told.say, broken: false });
      }
    } catch {
      // It is asked for again soon.
    }
  }, []);
  useEvery(EVERY, look);
  return { packages, unread, look };
}

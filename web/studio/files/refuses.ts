// Whether a web page refuses to be shown in a frame. The server asks the page once, and only one of the internet.
import { useEffect, useState } from "react";
import type { WireWebPage } from "../../formats/types.ts";
import { ask } from "../server.ts";

/** How long nobody types before it is asked, in ms. */
const RESTS = 800;
/** What was found out while this window is open. */
const known = new Map<string, Promise<boolean>>();

async function look(address: string): Promise<boolean> {
  const answer = await ask(`/api/web-page?${new URLSearchParams({ address })}`);
  return answer.ok && ((await answer.json()) as WireWebPage).refuses === true;
}

/** True: the page says so itself. False also when nobody knows. */
export function useRefuses(address: string | undefined): boolean {
  const [found, setFound] = useState<string>();
  useEffect(() => {
    if (!address?.startsWith("https://")) return;
    let isOver = false;
    const timer = setTimeout(async () => {
      const asked = known.get(address) ?? look(address).catch(() => false);
      known.set(address, asked);
      if ((await asked) && !isOver) setFound(address);
    }, RESTS);
    return () => {
      isOver = true;
      clearTimeout(timer);
    };
  }, [address]);
  return address !== undefined && found === address;
}

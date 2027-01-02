import { useEffect, useState } from "react";
import type { WireBeforeQuit } from "../../../formats/types.ts";
import { ask } from "../../server.ts";
import { whileSeen } from "../every.ts";

/** What changes outside Sidegrid when it closes, such as a call that is unmuted then. It can become so while this is open. */
export function useBeforeQuit(isAsked = true): string | undefined {
  const [say, setSay] = useState<string>();
  useEffect(() => {
    if (!isAsked) return;
    let isOpen = true;
    const look = async () => {
      const answer = await ask("/api/before-quit");
      const said = answer.ok ? ((await answer.json()) as WireBeforeQuit).say : undefined;
      if (isOpen) setSay(said);
    };
    const again = () => void look().catch(() => {});
    again();
    const end = whileSeen(3000, again);
    return () => {
      isOpen = false;
      end();
    };
  }, [isAsked]);
  return isAsked ? say : undefined;
}

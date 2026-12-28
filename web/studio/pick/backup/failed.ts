import { useEffect, useState } from "react";
import type { WireStatus } from "../../../formats/types.ts";
import { ask, onServer } from "../../server.ts";

/** Why the last backup on a schedule wasn't made, looked at again each time somebody comes back to the window. */
export function useFailed() {
  const [why, setWhy] = useState<string>();
  useEffect(() => {
    const look = async () => {
      const answer = await ask("/api/status").catch(() => undefined);
      if (answer?.ok) setWhy(((await answer.json()) as WireStatus).data?.backup);
    };
    const stop = onServer(look);
    window.addEventListener("focus", look);
    return () => {
      stop();
      window.removeEventListener("focus", look);
    };
  }, []);
  return why;
}

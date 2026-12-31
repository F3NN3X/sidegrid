import { useCallback, useState } from "react";
import type { WireData, WireStatus } from "../../formats/types.ts";
import { ask } from "../server.ts";
import { useEvery } from "./every.ts";

/** Studio can stay open for days: what goes wrong meanwhile is seen soon. */
const EVERY = 60_000;

/** What the server says of its data, looked at again and again while somebody can see it. Undefined until it is known. */
export function useServerStatus(): WireData | undefined {
  const [data, setData] = useState<WireData>();
  const look = useCallback(async () => {
    const answer = await ask("/api/status").catch(() => undefined);
    if (answer?.ok) setData(((await answer.json()) as WireStatus).data);
  }, []);
  useEvery(EVERY, look);
  return data;
}

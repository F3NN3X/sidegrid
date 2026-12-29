import { useCallback, useState } from "react";
import type { WireBackupTrouble, WireStatus } from "../../../formats/types.ts";
import { useEvery } from "../../frame/every.ts";
import { ask } from "../../server.ts";

/** Studio can stay open for days: one that fails meanwhile is seen soon. */
const EVERY = 60_000;

/** What is wrong with the backups on a schedule, looked at again and again while somebody can see it. */
export function useFailed() {
  const [trouble, setTrouble] = useState<WireBackupTrouble>();
  const look = useCallback(async () => {
    const answer = await ask("/api/status").catch(() => undefined);
    if (answer?.ok) setTrouble(((await answer.json()) as WireStatus).data?.backup);
  }, []);
  useEvery(EVERY, look);
  return trouble;
}

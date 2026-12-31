import { useServerStatus } from "../../frame/server-status.ts";

/** What is wrong with the backups on a schedule. */
export const useFailed = () => useServerStatus()?.backup;

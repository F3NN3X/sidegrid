import type { WireLookAtSend } from "../../../../formats/types.ts";

/** What of the user's own goes to Themely. */
export type Thing = Pick<WireLookAtSend, "kind" | "name">;

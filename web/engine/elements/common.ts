import type { ElementCommon } from "../../formats/types";

/** What the outermost node of every element has: its share of the room, and when it goes. */
export const common = ({ drop, grow }: ElementCommon) => ({
  "data-drop": drop,
  style: grow ? { flexGrow: grow, flexShrink: 1, flexBasis: 0 } : undefined,
});

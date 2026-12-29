// What is at a place on the page. It goes into what the engine shuts off from the rest.
import type { Point } from "../engine/actions/fingers.ts";

/** The innermost there. */
export function under({ x, y }: Point): Element | undefined {
  let found = document.elementFromPoint(x, y);
  for (;;) {
    const inner = found?.shadowRoot?.elementFromPoint(x, y);
    if (!inner || inner === found) return found ?? undefined;
    found = inner;
  }
}

export const above = (node: Element): Element | null | undefined =>
  node.assignedSlot ?? node.parentElement ?? (node.getRootNode() as ShadowRoot).host;

// Where a theme draws on a part: in a root of its own, under everything the part holds. The nodes of a card stay exactly those its widget
// has, whatever a theme draws there, so nothing that looks through a card ever meets them, and another theme takes none of them away.
import { keepsPace } from "../frames";
import drawn from "./drawn.css?inline";

let sheet: CSSStyleSheet | undefined;
function drawnSheet(): CSSStyleSheet {
  if (!sheet) {
    sheet = new CSSStyleSheet();
    sheet.replaceSync(drawn);
  }
  return sheet;
}

export interface Under {
  /** For the surface of its box and what lies on that. */
  box: Element;
  /** For what an element draws itself, over that. */
  drawing: Element;
}
const made = new WeakMap<Element, Under>();

/** The places to draw in under this node, if there are any already. */
export const hasUnder = (node: Element): Under | undefined => made.get(node);

/** The places to draw in under this node. Undefined for one that can't have any, such as an icon. */
export function underOf(node: Element): Under | undefined {
  const known = made.get(node);
  if (known) return known;
  let root: ShadowRoot;
  try {
    root = node.attachShadow({ mode: "open" });
  } catch {
    return undefined;
  }
  root.adoptedStyleSheets = [drawnSheet()];
  keepsPace(root);
  const under = document.createElement("div");
  under.className = "under";
  under.setAttribute("aria-hidden", "true");
  const [box, drawing] = [document.createElement("i"), document.createElement("i")];
  under.append(box, drawing);
  root.append(under, document.createElement("slot"));
  const all = { box, drawing };
  made.set(node, all);
  return all;
}

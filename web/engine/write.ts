// How a reader writes into its nodes: only what is another, so a value that stays the same costs the browser nothing.

/** Sets an attribute, or takes it away. Whether it was another. */
export function mark(node: Element, name: string, value: string | undefined): boolean {
  if (node.getAttribute(name) === (value ?? null)) return false;
  if (value === undefined) node.removeAttribute(name);
  else node.setAttribute(name, value);
  return true;
}

/** Writes a text into a node that holds nothing else. Whether it was another. */
export function say(node: Element, text: string): boolean {
  const own = node.firstChild;
  if ((own?.nodeValue ?? "") === text) return false;
  // A text whose colons stood apart is one again.
  if (node.childElementCount) node.replaceChildren(text);
  else if (own) own.nodeValue = text;
  else node.append(text);
  return true;
}

/** The words of a state, as the theme's rules look for them. */
export const states = (...words: (string | undefined)[]) => words.filter(Boolean).join(" ") || undefined;

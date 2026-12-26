// A text whose colons go on and off, as those of a clock do. The one clock of what blinks turns them: see blink.ts.
import { blink } from "../../theme/blink";

const colon = () => {
  const node = document.createElement("i");
  node.className = "colon";
  // A second there, a second gone.
  node.style.setProperty("--round", "2s");
  node.textContent = ":";
  return node;
};

/** Writes a text with its colons apart. Whether it was another. As long as they stand between as many pieces, they stay the same nodes. */
export function sayBlinking(node: Element, text: string): boolean {
  const isApart = node.childNodes.length === 0 || node.querySelector(".colon") !== null || !text.includes(":");
  if (node.textContent === text && isApart) return false;
  const pieces = text.split(":");
  const old = [...node.childNodes];
  if (old.length === pieces.length * 2 - 1 && old.every((one, i) => (i % 2 === 1) === one instanceof HTMLElement)) {
    pieces.forEach((piece, i) => {
      if (old[i * 2].nodeValue !== piece) old[i * 2].nodeValue = piece;
    });
    return true;
  }
  const colons = pieces.slice(1).map(colon);
  node.replaceChildren(
    ...pieces.flatMap((piece, i) => [...(i ? [colons[i - 1]] : []), document.createTextNode(piece)]),
  );
  blink(colons);
  return true;
}

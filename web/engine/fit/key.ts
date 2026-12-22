// What a card's size depends on, in one place: two cards with the same key are drawn at the same size, so whatever can change a size has to
// be in it, and nothing that a value changes.
//   theme        its fonts, how its text is written and what it leaves free. A palette and a card's own colours change no size
//   of           the card as it was set up (settings, names, what is hidden, overflow), its layout, and which version of the widget it is
//   room, scale  how large it is, and how much larger or smaller somebody wants it
//   parts        everything that is there: which `if` holds, how many rows and columns there are, what is empty, how long each text is,
//                and how wide each number can become. The units are in those
// Fonts that are not there yet are not in the theme, so with them it is another one.

/** What decides a card's size, beside what is in it. */
export interface About {
  /** Its widget, its layout and what was chosen for it. */
  of: string;
  width: number;
  height: number;
  /** A little larger or smaller than it would be. */
  scale: number;
  /** The least its widget is made for. It is the widget's own, so it is in `of`. */
  min?: { width: number; height: number };
}

/** What says of a part how it lies, and changes with a value. */
const LIES = ["data-empty", "data-none", "data-across"];

/** A part as it takes room. Digits are all as wide as a 0, so another number is still the same. */
function told(node: Element): string {
  const own = node.matches(".text:not(.more), .room") ? (node.textContent ?? "").replace(/\d/g, "0") : "";
  const columns = (node as HTMLElement).style.getPropertyValue("--across");
  return `${node.localName} ${node.getAttribute("class")} ${LIES.filter((name) => node.hasAttribute(name))} ${columns} ${own}`;
}

export function keyOf(theme: string, { of, width, height, scale }: About, body: HTMLElement): string {
  // The places of a field of colour and those on a drawing take the room there is, however many there are.
  const parts = [...body.querySelectorAll("*:not(svg *, .heat > *, .place, .place *)")].map(told);
  return [theme, `${width} ${height} ${scale}`, of, ...parts].join("\n");
}

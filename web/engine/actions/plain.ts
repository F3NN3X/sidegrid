/** What isn't seen, and what turns the direction of what follows: `is_odd` in sidegrid-sources/src/words.rs. */
const ODD = /[\p{Cc}\u061c\u200b\u200e\u200f\u2028-\u202e\u2066-\u2069]/gu;

/** A text as a source sends it on, in one line. */
export const plain = (text: string): string => text.replace(/[\t\n\r\u2028\u2029]/g, " ").replace(ODD, "");

// What fits what is typed, the best first. Pure.

/** The kinds, in the order they stand in where two fit as well. */
export const KINDS = ["Do", "Section", "Connection", "Screen", "Page", "Widget", "Theme", "Help", "Value"] as const;

export interface Thing {
  /** Tells it from all others, also the next time the studio is open. */
  id: string;
  kind: (typeof KINDS)[number];
  title: string;
  about?: string;
  /** More that it is found by. */
  more?: string;
  run: () => void;
}

const wordsOf = (text: string) =>
  text
    .toLowerCase()
    .split(/[^\p{L}\p{N}]+/u)
    .filter(Boolean);

/** Whether a word begins with what is typed, give or take `most` letters: wrong, missing, too many or two the wrong way round. */
function isNear(typed: string, word: string, most: number): boolean {
  if (word.length < typed.length - most) return false;
  const end = Math.min(word.length, typed.length + most);
  let before: number[] = [];
  let last = Array.from({ length: end + 1 }, (_, i) => i);
  for (let i = 1; i <= typed.length; i++) {
    const row = [i];
    for (let j = 1; j <= end; j++) {
      const cost = typed[i - 1] === word[j - 1] ? 0 : 1;
      let least = Math.min((last[j] as number) + 1, (row[j - 1] as number) + 1, (last[j - 1] as number) + cost);
      if (i > 1 && j > 1 && typed[i - 1] === word[j - 2] && typed[i - 2] === word[j - 1])
        least = Math.min(least, (before[j - 2] as number) + 1);
      row.push(least);
    }
    if (Math.min(...row) > most) return false;
    before = last;
    last = row;
  }
  return Math.min(...last) <= most;
}

const slackOf = (word: string) => (word.length >= 8 ? 2 : word.length >= 4 ? 1 : 0);

/** Takes all there is once, and then answers each key quickly. */
export function finder(things: readonly Thing[]): (asked: string) => Thing[] {
  const read = things.map((thing) => {
    const title = thing.title.toLowerCase();
    const all = `${title} ${thing.about ?? ""} ${thing.more ?? ""}`.toLowerCase();
    return { thing, title, all, heads: wordsOf(title), words: wordsOf(all), kind: KINDS.indexOf(thing.kind) };
  });
  return (asked) => {
    const typed = asked.trim().toLowerCase();
    const words = typed.split(/\s+/).filter(Boolean);
    if (words.length === 0) return [];
    const found: { one: (typeof read)[number]; rank: number }[] = [];
    for (const one of read) {
      const starts = words.every((word) => one.heads.some((head) => head.startsWith(word)));
      let rank: number;
      if (one.title.startsWith(typed)) rank = 0;
      else if (starts) rank = 1;
      else if (words.every((word) => one.title.includes(word))) rank = 2;
      else if (words.every((word) => one.all.includes(word))) rank = 3;
      else if (
        words.every((word) => one.all.includes(word) || one.words.some((other) => isNear(word, other, slackOf(word))))
      )
        rank = 4;
      else continue;
      found.push({ one, rank });
    }
    found.sort(
      (a, b) =>
        a.rank - b.rank ||
        a.one.kind - b.one.kind ||
        a.one.title.length - b.one.title.length ||
        a.one.title.localeCompare(b.one.title),
    );
    return found.map(({ one }) => one.thing);
  };
}

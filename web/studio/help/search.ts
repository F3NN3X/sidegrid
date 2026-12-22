// Looks through the articles: each part of one, from a heading to the next, is found by itself. Pure.
import type { Article, Block, Run } from "virtual:help";

export interface Part {
  /** Where it is: an article, or a heading in one. */
  to: string;
  title: string;
  heading: string;
  text: string;
}

export interface Hit extends Part {
  /** What stands round the first word that was found: before it, the word, and after it. */
  around: [string, string, string];
}

const MOST = 30;
const [BEFORE, AFTER] = [50, 110];

export const plain = (runs: readonly Run[]): string =>
  runs
    .map((run) => {
      if (typeof run === "string") return run;
      if (run.is === "code") return run.text;
      return run.is === "keys" ? run.keys.join("+") : plain(run.runs);
    })
    .join("");

function textOf(block: Block): string {
  switch (block.is) {
    case "heading":
    case "picture":
      return "";
    case "code":
      return block.text;
    case "list":
      return block.items.map(plain).join(" ");
    case "table":
      return [block.head, ...block.rows].map((row) => row.map(plain).join(" ")).join(" ");
    default:
      return plain(block.runs);
  }
}

export function partsOf(articles: readonly Article[]): Part[] {
  return articles.flatMap(({ id, title, blocks }) => {
    const parts: Part[] = [{ to: id, title, heading: "", text: "" }];
    for (const block of blocks) {
      const last = parts.at(-1) as Part;
      if (block.is === "heading") parts.push({ to: `${id}/${block.id}`, title, heading: block.text, text: "" });
      else last.text = `${last.text} ${textOf(block)}`.trim();
    }
    return parts;
  });
}

function around(text: string, words: readonly string[]): Hit["around"] {
  const small = text.toLowerCase();
  const word = words.find((one) => small.includes(one)) ?? "";
  const at = word ? small.indexOf(word) : 0;
  const from = Math.max(0, at - BEFORE);
  const to = at + word.length;
  const cut = text.length > to + AFTER ? "…" : "";
  return [(from > 0 ? "…" : "") + text.slice(from, at), text.slice(at, to), text.slice(to, to + AFTER) + cut];
}

/** The parts with every word in them, first those that have them in the title or the heading. */
export function search(parts: readonly Part[], typed: string): Hit[] {
  const words = typed.toLowerCase().split(/\s+/).filter(Boolean);
  const found = parts.flatMap((part) => {
    const [title, heading] = [part.title.toLowerCase(), part.heading.toLowerCase()];
    const all = `${title} ${heading} ${part.text.toLowerCase()}`;
    if (!words.every((word) => all.includes(word))) return [];
    // The heading says more of a part than the title, which all parts of the article have.
    const rank = words.reduce(
      (sum, word) => sum + (heading.includes(word) ? 3 : 0) + (title.includes(word) ? 2 : 0),
      0,
    );
    return [{ part, rank: part.heading === "" ? rank * 2 : rank }];
  });
  found.sort((a, b) => b.rank - a.rank);
  return found.slice(0, MOST).map(({ part }) => ({ ...part, around: around(part.text, words) }));
}

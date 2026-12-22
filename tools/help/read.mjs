// Reads an article of Help: the part of Markdown that GitHub and the studio both show. Whatever is no part of that is a problem, with its
// line, so nothing is lost without a word. Pure.

/** What a key is called in an article. A letter or a sign is one too, beside another. */
const NAMED = /^(Ctrl|Shift|Alt|Enter|Esc|Tab|Space|Del|Insert|Arrows|[←→↑↓]|F\d{1,2})$/;
const ALONE = /^[?/+-]$/;
const NOTES = { NOTE: "info", WARNING: "alert" };

/** The keys in `Ctrl+K`, or nothing when it is no key. */
export function keysIn(code) {
  if (ALONE.test(code) || NAMED.test(code)) return [code];
  const parts = code.split(/\+(?=.)/);
  const held = parts.slice(0, -1);
  const isHeld = held.length > 0 && held.every((part) => /^(Ctrl|Shift|Alt)$/.test(part));
  return isHeld && (NAMED.test(parts.at(-1)) || /^\S$/.test(parts.at(-1))) ? parts : undefined;
}

/** What GitHub calls a heading in a link. One that is there already gets a number. */
function slugs() {
  const taken = new Map();
  return (text) => {
    const slug = text
      .toLowerCase()
      .replace(/[^\p{L}\p{N}\s_-]/gu, "")
      .replace(/\s/g, "-");
    const times = taken.get(slug) ?? 0;
    taken.set(slug, times + 1);
    return times ? `${slug}-${times}` : slug;
  };
}

const INLINE =
  /`(?<code>[^`]+)`|\*\*(?<bold>.+?)\*\*|\*(?<soft>[^*]+)\*|!\[(?<alt>[^\]]*)\]\((?<src>[^)]+)\)|\[(?<text>[^\]]+)\]\((?<to>[^)]+)\)/g;

/** Its text as runs: plain text is itself, and the rest says what it is. */
function inline(text, wrong) {
  const runs = [];
  const plain = (part) => {
    if (part === "") return;
    if (/<\/?[a-z][^>]*>/i.test(part)) wrong("there is HTML here, and none is shown");
    if (/[`[\]]|\*\*/.test(part)) wrong(`“${part.trim()}” has a mark that isn't closed`);
    runs.push(part);
  };
  let last = 0;
  for (const match of text.matchAll(INLINE)) {
    plain(text.slice(last, match.index));
    last = match.index + match[0].length;
    const { code, bold, soft, src, text: words, to } = match.groups;
    if (src !== undefined) wrong("a picture stands on a line of its own");
    else if (code !== undefined) {
      const keys = keysIn(code);
      runs.push(keys ? { is: "keys", keys } : { is: "code", text: code });
    } else if (bold !== undefined) runs.push({ is: "bold", runs: inline(bold, wrong) });
    else if (soft !== undefined) runs.push({ is: "soft", runs: inline(soft, wrong) });
    else runs.push({ is: "link", to, runs: inline(words, wrong) });
  }
  plain(text.slice(last));
  return runs;
}

const cells = (line) =>
  line
    .trim()
    .replace(/^\||\|$/g, "")
    .split("|")
    .map((cell) => cell.trim());
const ITEM = /^(?:-|(\d+)\.) (.+)$/;
const OTHER = /^(#|>|\||```|!\[|<!--|(-|\d+\.) )/;

/**
 * The article: its title, what it begins with, and its blocks, each with the line it is on. `wrong(line, what)` hears each problem.
 */
export function read(source, wrong) {
  const lines = source.replaceAll("\r\n", "\n").split("\n");
  const blocks = [];
  const slugOf = slugs();
  let title = "";
  let at = 0;
  const textOf = (text, line) => inline(text, (what) => wrong(line, what));
  /** Goes on for as long as the lines are of it. */
  const take = (is) => {
    const from = at;
    while (at < lines.length && is(lines[at])) at += 1;
    return lines.slice(from, at);
  };
  while (at < lines.length) {
    const text = lines[at];
    const line = at + 1;
    if (text.trim() === "") {
      at += 1;
    } else if (text.startsWith("<!--")) {
      take((one) => !one.includes("-->"));
      at += 1;
    } else if (text.startsWith("# ")) {
      if (title || blocks.length > 0) wrong(line, "an article has one title, at its top");
      title = text.slice(2).trim();
      slugOf(title);
      at += 1;
    } else if (/^#{2,3} /.test(text)) {
      const [marks] = text.split(" ");
      const words = text.slice(marks.length + 1).trim();
      blocks.push({ is: "heading", level: marks.length, id: slugOf(words), text: words, line });
      at += 1;
    } else if (text.startsWith("#")) {
      wrong(line, "a heading is ## or ###, and then a space");
      at += 1;
    } else if (text.startsWith("```")) {
      at += 1;
      const code = take((one) => !one.startsWith("```"));
      if (at >= lines.length) wrong(line, "this ``` isn't closed");
      at += 1;
      blocks.push({ is: "code", text: code.join("\n"), line });
    } else if (text.startsWith(">")) {
      const [first, ...rest] = take((one) => one.startsWith(">")).map((one) => one.replace(/^> ?/, ""));
      const kind = NOTES[/^\[!(\w+)\]$/.exec(first)?.[1]];
      if (!kind) wrong(line, "a note begins with > [!NOTE] or > [!WARNING]");
      blocks.push({ is: "note", kind, runs: textOf(rest.join(" "), line + 1), line });
    } else if (text.startsWith("|")) {
      const [head, marks, ...rows] = take((one) => one.startsWith("|")).map(cells);
      if (!marks?.every((cell) => /^:?-+:?$/.test(cell))) wrong(line, "a table has | --- | under its first line");
      rows.forEach((row, i) => {
        if (row.length !== head.length) wrong(line + 2 + i, `this row has ${row.length} cells, and not ${head.length}`);
      });
      blocks.push({
        is: "table",
        head: head.map((cell) => textOf(cell, line)),
        rows: rows.map((row, i) => row.map((cell) => textOf(cell, line + 2 + i))),
        line,
      });
    } else if (ITEM.test(text)) {
      const isNumbered = /^\d/.test(text);
      const items = [];
      while (at < lines.length && (ITEM.test(lines[at]) || (items.length > 0 && /^ {2,}\S/.test(lines[at])))) {
        const [, number, words] = ITEM.exec(lines[at]) ?? [];
        if (words === undefined) {
          if (ITEM.test(lines[at].trim())) wrong(at + 1, "a list in a list isn't shown");
          items.at(-1).text += ` ${lines[at].trim()}`;
        } else if ((number !== undefined) !== isNumbered) break;
        else items.push({ text: words, line: at + 1 });
        at += 1;
      }
      blocks.push({
        is: "list",
        isNumbered,
        items: items.map((item) => textOf(item.text, item.line)),
        lines: items.map((item) => item.line),
        line,
      });
    } else if (text.startsWith("![")) {
      const [, alt, src] = /^!\[([^\]]*)\]\(([^)]+)\)$/.exec(text.trim()) ?? [];
      if (!src) wrong(line, "a picture stands on a line of its own");
      if (src && !alt) wrong(line, "a picture says what is on it, between [ and ]");
      blocks.push({ is: "picture", alt, src, line });
      at += 1;
    } else {
      const words = take((one) => one.trim() !== "" && !OTHER.test(one));
      // It looked like something else and is none of it.
      if (words.length === 0) {
        wrong(line, "this can't be read");
        at += 1;
      }
      blocks.push({ is: "text", runs: textOf(words.join(" "), line), line });
    }
  }
  if (!title) wrong(1, "an article begins with # and its title");
  const [first] = blocks;
  if (first?.is !== "text") wrong(first?.line ?? 1, "under the title is a sentence of what the article is about");
  return { title, blocks };
}

/** Every run in it, also those within others, with the line it is on. Of a text that goes over several it is the first. */
export function* runsOf(blocks) {
  function* within(runs, line) {
    for (const run of runs) {
      if (typeof run === "string") continue;
      yield { run, line };
      if (run.runs) yield* within(run.runs, line);
    }
  }
  for (const block of blocks) {
    const { runs = [], items = [], lines, head = [], rows = [], line } = block;
    yield* within(runs, line);
    for (const [i, item] of items.entries()) yield* within(item, lines[i]);
    // Under the head of a table is the line that says it is one.
    for (const [i, row] of [head, [], ...rows].entries()) for (const cell of row) yield* within(cell, line + i);
  }
}

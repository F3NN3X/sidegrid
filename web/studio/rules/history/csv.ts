// The history as a file for a spreadsheet. Pure.

/** A spreadsheet runs a cell that begins so, and a text of an alert can come from anywhere: the quote mark before it keeps it a text. */
const RUNS = /^[=+\-@\t\r]/;

const cell = (text: string) => `"${(RUNS.test(text) ? `'${text}` : text).replaceAll('"', '""')}"`;

/** With a mark before it, so a spreadsheet reads °C and the like as they are. */
export const csvOf = (rows: readonly (readonly string[])[], separator: string) =>
  `\uFEFF${rows.map((row) => `${row.map(cell).join(separator)}\r\n`).join("")}`;

/** Where a number has a comma in it, a spreadsheet parts the columns with something else. `locale` left out: that of this PC. */
export const separatorOf = (locale?: string) =>
  new Intl.NumberFormat(locale).formatToParts(1.5).some(({ type, value }) => type === "decimal" && value === ",")
    ? ";"
    : ",";

const two = (n: number) => String(n).padStart(2, "0");

/** The time of this PC, in an order that sorts: 2026-04-01 21:05:09. */
export function stampOf(at: number): string {
  const d = new Date(at);
  return `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())} ${two(d.getHours())}:${two(d.getMinutes())}:${two(d.getSeconds())}`;
}

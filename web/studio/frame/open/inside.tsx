import type { WireInside } from "../../../formats/types.ts";
import styles from "./package-question.module.css";

const listed = new Intl.ListFormat("en", { type: "conjunction" });
const KINDS = [
  ["screens", "screen"],
  ["widgets", "widget"],
  ["themes", "theme"],
] as const;
/** So many are named. */
const MOST = 6;

/** What is in a package, a line for each kind. */
export function Inside({ inside }: { inside: WireInside }) {
  const lines = KINDS.flatMap(([kind, word]) => {
    const names = inside[kind].map(({ title }) => title);
    if (names.length === 0) return [];
    const more = names.length - MOST;
    const shown = more > 0 ? [...names.slice(0, MOST), `${more} more`] : names;
    return [{ kind, what: `${names.length} ${word}${names.length === 1 ? "" : "s"}`, names: listed.format(shown) }];
  });
  return (
    <ul className={styles.inside}>
      {inside.plugin && (
        <li>
          <b>A data source</b>
        </li>
      )}
      {lines.map(({ kind, what, names }) => (
        <li key={kind}>
          <b>{what}</b> <span>{names}</span>
        </li>
      ))}
    </ul>
  );
}

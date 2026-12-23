import type { Card } from "../../../formats/types.ts";
import { Choice } from "../../../ui/choice.tsx";
import { Group } from "../../../ui/details.tsx";
import { Line } from "../../form/line.tsx";
import { sourceOf } from "../../pick/widget/thing.ts";
import type { Editing } from "../editing.ts";
import { onCards } from "../several/changes.ts";
import { connect, connectionsFor } from "./connection.tsx";

/** What no connection is called: the cards show different ones. */
const DIFFERENT = "*";

const shownOn = ({ connection = "", connections }: Card) =>
  connections === undefined ? connection : connections.length === 1 ? (connections[0] as string) : DIFFERENT;

/** Which connection these cards show, for all of them at once: a line for each kind that at least two of them can take. */
export function CommonConnection({ edit, cards }: { edit: Editing; cards: readonly Card[] }) {
  const { file, around } = edit;
  const bySource = new Map<string, Card[]>();
  for (const card of cards) {
    if (!around.widgets.get(card.widget)?.doc) continue;
    const source = sourceOf(around, card.widget);
    bySource.set(source, [...(bySource.get(source) ?? []), card]);
  }
  const lines = [...bySource].flatMap(([source, own]) => {
    const all = connectionsFor(edit, own[0] as Card, around.widgets.get((own[0] as Card).widget)?.doc);
    return own.length > 1 && all.length > 0 ? [{ source, own, all }] : [];
  });
  if (lines.length === 0) return null;
  return (
    <Group title="Connection of these widgets">
      {lines.map(({ source, own, all }) => {
        const [first, ...others] = own.map(shownOn);
        const value = others.every((one) => one === first) ? (first as string) : DIFFERENT;
        const options = all.map(({ id, name }) => ({ value: id, title: name }));
        // Without one said, a source of Sidegrid's own shows its first.
        if (!source.startsWith("pkg.")) options.unshift({ value: "", title: "The first one" });
        if (value === DIFFERENT) options.unshift({ value: DIFFERENT, title: "Different ones" });
        const title =
          around.packages[source.slice("pkg.".length)] ?? around.sources.find(({ id }) => id === source)?.title;
        const ids = own.map(({ id }) => id);
        return (
          <Line key={source} isWide label={title ?? "Connection"} hint={`For ${own.length} widgets`}>
            <Choice
              options={options}
              value={value}
              onChange={({ target }) =>
                target.value !== DIFFERENT &&
                file.change(onCards(ids, (card) => connect(card, target.value || undefined)))
              }
            />
          </Line>
        );
      })}
    </Group>
  );
}

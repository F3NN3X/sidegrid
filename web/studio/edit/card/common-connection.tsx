import type { Card, Widget } from "../../../formats/types.ts";
import { Choice } from "../../../ui/choice.tsx";
import { Group } from "../../../ui/details.tsx";
import type { Around } from "../../draw/around.ts";
import { Line } from "../../form/line.tsx";
import { sourceOf } from "../../pick/widget/thing.ts";
import type { Editing } from "../editing.ts";
import { onCards } from "../several/changes.ts";
import { connect, connectionsFor } from "./connection.tsx";

/** What no connection is called: the cards show different ones. */
const DIFFERENT = "*";

const shownOn = ({ connection = "", connections }: Card) =>
  connections === undefined ? connection : connections.length === 1 ? (connections[0] as string) : DIFFERENT;

/**
 * Which kind of connection of its plugin a card shows: the one all commands of its widget are for, or that of the connection it has.
 * Undefined: its plugin has only one, or it can't be told.
 */
export function kindOf(
  { can, connections }: Pick<Around, "can" | "connections">,
  source: string,
  { connection }: Card,
  doc: Widget,
): string | undefined {
  const front = `${source}.*.`;
  const its = can.filter(({ name }) => name.startsWith(front));
  const all = connections.filter(({ of }) => of === source);
  const kinds = new Set([...its.map(({ connection: kind }) => kind), ...all.map(({ kind }) => kind)]);
  kinds.delete(undefined);
  if (kinds.size < 2) return undefined;
  const text = JSON.stringify(doc);
  const sent = its.filter(({ name }) => text.includes(`"this.${name.slice(front.length)}"`));
  const [told, ...others] = new Set(sent.flatMap(({ connection: kind }) => kind ?? []));
  if (told !== undefined && others.length === 0) return told;
  return all.find(({ id }) => id === connection)?.kind;
}

/** Which connection these cards show, for all of them at once: a line for each kind that at least two of them can take. */
export function CommonConnection({ edit, cards }: { edit: Editing; cards: readonly Card[] }) {
  const { file, around } = edit;
  const byKind = new Map<string, { source: string; kind?: string; own: Card[] }>();
  for (const card of cards) {
    const doc = around.widgets.get(card.widget)?.doc;
    if (!doc) continue;
    const source = sourceOf(around, card.widget);
    const kind = kindOf(around, source, card, doc);
    const key = `${source}/${kind ?? ""}`;
    byKind.set(key, { source, kind, own: [...(byKind.get(key)?.own ?? []), card] });
  }
  const lines = [...byKind].flatMap(([key, { source, kind, own }]) => {
    const all = connectionsFor(edit, own[0] as Card, around.widgets.get((own[0] as Card).widget)?.doc);
    const its = all.filter((one) => kind === undefined || !("kind" in one) || one.kind === kind);
    return own.length > 1 && its.length > 0 ? [{ key, source, own, all: its }] : [];
  });
  /** Of two lines with the same name, each says which widgets it is for. */
  const hintOf = (source: string, own: Card[]) => {
    const isAlone = lines.filter((one) => one.source === source).length === 1;
    const titles = new Set(own.map(({ title, widget }) => title ?? around.widgets.get(widget)?.doc?.title ?? widget));
    return isAlone ? `For ${own.length} widgets` : `For ${[...titles].join(", ")}`;
  };
  if (lines.length === 0) return null;
  return (
    <Group title="Connection of these widgets">
      {lines.map(({ key, source, own, all }) => {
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
          <Line key={key} isWide label={title ?? "Connection"} hint={hintOf(source, own)}>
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

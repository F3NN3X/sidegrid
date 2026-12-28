import type { Card, Widget } from "../../../formats/types.ts";
import { Choice } from "../../../ui/choice.tsx";
import { Tick } from "../../../ui/switch.tsx";
import { isEditor } from "../../editor.ts";
import { Line } from "../../form/line.tsx";
import type { Editing } from "../editing.ts";
import { put } from "./changes.ts";
import type { SetCard } from "./panel.tsx";
import styles from "./shown.module.css";

interface Props {
  edit: Editing;
  card: Card;
  widget: Widget | undefined;
  setCard: SetCard;
}

/** Has one of the two at most: a card can't have both. */
export const connect = (card: Card, one: string | undefined, several?: Card["connections"]): Card =>
  put(put(card, "connection", one), "connections", several);

/** Those the card could show: of its plugin, or of the source of Sidegrid's own that its widget reads. */
export function connectionsFor({ around }: Editing, card: Card, widget: Widget | undefined) {
  const of = widget?.source ?? `pkg.${card.widget.split("/")[0]}`;
  return [...around.connections, ...around.places].filter((one) => one.of === of);
}

/** Which of the user's connections the card shows: one, or several where its widget can. Nothing when there is no choice. */
export function Connection({ edit, card, widget, setCard }: Props) {
  const all = connectionsFor(edit, card, widget);
  const { connection, connections } = card;
  const isOfPlugin = !widget?.source || widget.source.startsWith("pkg.");
  const chosen = connections === "all" ? all.map(({ id }) => id) : (connections ?? (connection ? [connection] : []));
  const gone = chosen.filter((id) => !all.some((one) => one.id === id));
  // Another PC knows only those that bring it a value, and can't say that one is gone.
  if (all.length === 0 && (gone.length === 0 || isEditor)) return null;
  if (!widget?.several && connections === undefined) {
    // Without one said, a source of Sidegrid's own shows its first. A plugin's has to be said.
    const options = all.map(({ id, name }) => ({ value: id, title: name }));
    if (!isOfPlugin) options.unshift({ value: "", title: "First available" });
    return (
      <Line isWide label="Connection">
        <Choice
          options={options}
          value={connection ?? ""}
          onChange={({ target }) => setCard((now) => connect(now, target.value || undefined))}
        />
      </Line>
    );
  }
  const tick = (id: string, isOn: boolean) =>
    setCard((now) => {
      const had =
        now.connections === "all" ? all.map((one) => one.id) : (now.connections ?? [now.connection ?? []].flat());
      const [first, ...others] = isOn ? [...had.filter((one) => one !== id), id] : had.filter((one) => one !== id);
      return first === undefined ? undefined : connect(now, undefined, [first, ...others]);
    });
  const setAll = (isOn: boolean) =>
    setCard((now) => {
      const [first, ...others] = all.map(({ id }) => id);
      return connect(now, undefined, isOn || first === undefined ? "all" : [first, ...others]);
    });
  return (
    <Line label="Connections" isTall>
      <div className={styles.parts}>
        <Tick checked={connections === "all"} onChange={({ target }) => setAll(target.checked)}>
          All, including future widgets
        </Tick>
        {[
          ...all,
          ...gone.map((id) => ({ id, name: isEditor ? id : `${id} unavailable. Choose another connection.` })),
        ].map(({ id, name }) => (
          <Tick
            key={id}
            checked={chosen.includes(id)}
            // One of them has to stay.
            disabled={chosen.length === 1 && chosen[0] === id}
            onChange={({ target }) => tick(id, target.checked)}
          >
            {name}
          </Tick>
        ))}
      </div>
    </Line>
  );
}

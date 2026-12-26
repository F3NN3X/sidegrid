import type { Card, Widget } from "../../../formats/types.ts";
import { Group } from "../../../ui/details.tsx";
import { Switch } from "../../../ui/switch.tsx";
import { Line } from "../../form/line.tsx";
import { orNone, put } from "./changes.ts";
import type { SetCard } from "./panel.tsx";

/** Seconds one stays when the widget doesn't say (engine/over/details.tsx). */
const STAYS = 20;

/** What the widget opens by itself, each with a switch for this card. In the file is only what is off. */
export function Opens({ card, widget, setCard }: { card: Card; widget: Widget | undefined; setCard: SetCard }) {
  const rules = widget?.details?.opens ?? [];
  if (rules.length === 0) return null;
  const set = (id: string, isOn: boolean) =>
    setCard((now) => put(now, "opens", orNone(put(now.opens ?? {}, id, isOn ? undefined : false))));
  return (
    <Group title="Opens by itself">
      {rules.map(({ id, title, seconds = STAYS }) => (
        <Line key={id} label={title} hint={`Stays for ${seconds} seconds, or until you close it once you touch it.`}>
          <Switch checked={card.opens?.[id] !== false} onChange={({ target }) => set(id, target.checked)} />
        </Line>
      ))}
    </Group>
  );
}

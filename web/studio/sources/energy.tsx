import { useEffect, useState } from "react";
import { Choice } from "../../ui/choice.tsx";
import { Text } from "../../ui/field.tsx";
import { Note } from "../../ui/note.tsx";
import { NumberField } from "../../ui/number.tsx";
import { withEnergy } from "../files/at-sources.ts";
import { troubleOf } from "../files/trouble.ts";
import { useFile } from "../files/use.ts";
import { Fold } from "../form/fold.tsx";
import { Line } from "../form/line.tsx";
import { isItem } from "../form/settings.ts";
import { theLive } from "../live.ts";
import part from "./part.module.css";

interface Sensor {
  value: string;
  title: string;
}

/** Every sensor of this PC that says a power, but for those of a processor or a graphics card: they are counted already, and no whole PC. */
function useSensors(): readonly Sensor[] {
  const [sensors, setSensors] = useState<readonly Sensor[]>([]);
  useEffect(
    () =>
      theLive().listen("pc.sensors", (_, rows) => {
        const next = (Array.isArray(rows) ? rows : []).flatMap((row) =>
          isItem(row) && row.kind === "power" && !row.part && typeof row.id === "string"
            ? [{ value: row.id, title: typeof row.name === "string" ? row.name : row.id }]
            : [],
        );
        setSensors((before) => (JSON.stringify(before) === JSON.stringify(next) ? before : next));
      }),
    [],
  );
  return sensors;
}

/** What a kWh costs, and which sensor measures the whole PC. */
export function EnergyPrice() {
  const { file, ...settings } = useFile("settings");
  const sensors = useSensors();
  const { price, currency, sensor } = settings.doc?.energy ?? {};
  const trouble = troubleOf(settings);
  const isGone = sensor !== undefined && !sensors.some(({ value }) => value === sensor);
  const options = [
    { value: "", title: "None: count processor and graphics card" },
    ...(isGone ? [{ value: sensor, title: "Chosen sensor, unavailable" }] : []),
    ...sensors,
  ];
  return (
    <section aria-label="Energy price" className={part.auto}>
      <Fold id="energy-price" title="Energy price">
        <p className={part.lead}>The Energy used widget shows costs with this price.</p>
        <Line label="Price per kWh" isWide>
          <NumberField
            value={price}
            min={0}
            max={100_000}
            step={0.01}
            placeholder="None"
            disabled={!settings.doc}
            onValue={(next) => file.change((doc) => withEnergy(doc, "price", next || undefined))}
          />
        </Line>
        <Line label="Currency" isWide>
          <Text
            value={currency ?? ""}
            maxLength={6}
            placeholder="€, $ or kr"
            disabled={!settings.doc}
            onChange={({ target }) => file.change((doc) => withEnergy(doc, "currency", target.value || undefined))}
          />
        </Line>
        <Line
          label="Power sensor of the whole PC"
          hint="Some power supplies have one. Without it, only what the processor and graphics card say is counted, which is less than the PC takes from the socket."
          isWide
        >
          <Choice
            options={options}
            value={sensor ?? ""}
            disabled={!settings.doc}
            onChange={({ target }) => file.change((doc) => withEnergy(doc, "sensor", target.value || undefined))}
          />
        </Line>
        {trouble && <Note kind="alert">{trouble}</Note>}
      </Fold>
    </section>
  );
}

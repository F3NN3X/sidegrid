import { Note } from "../../ui/note.tsx";
import { NumberField } from "../../ui/number.tsx";
import { NEAR, withNear } from "../files/at-sources.ts";
import { troubleOf } from "../files/trouble.ts";
import { useFile } from "../files/use.ts";
import { Line } from "../form/line.tsx";

/** A day, as the settings have it. */
const MOST = 1440;

/** From when an appointment counts as near. It is the same for all calendars. */
export function Near() {
  const { file, ...settings } = useFile("settings");
  const near = settings.doc?.calendar?.near;
  const trouble = troubleOf(settings);
  return (
    <>
      <Line
        label="An appointment is near, in minutes before it"
        hint="For all your calendars. From then on the ring of Time rings fills, and the value “How near the next appointment is” goes from 0 to 100 %."
        onReset={near === undefined ? undefined : () => file.change((doc) => withNear(doc, undefined))}
      >
        <NumberField
          value={near ?? NEAR}
          min={0}
          max={MOST}
          disabled={!settings.doc}
          onValue={(minutes) => minutes !== undefined && file.change((doc) => withNear(doc, minutes))}
        />
      </Line>
      {trouble && <Note kind="alert">{trouble}</Note>}
    </>
  );
}

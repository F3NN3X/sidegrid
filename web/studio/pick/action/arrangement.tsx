import { Choice } from "../../../ui/choice.tsx";
import { Note } from "../../../ui/note.tsx";
import { isEditor, ONLY_HERE } from "../../editor.ts";
import { Line } from "../../form/line.tsx";
import { useKeptMonitors } from "../monitors/kept.ts";
import { DesktopOff } from "../monitors/off.tsx";

interface Props {
  value: string;
  onValue: (id: string) => void;
}

/** Which arrangements there are, another PC isn't told. */
const Elsewhere = ({ value }: Props) => (
  <Note>
    <p>{value ? "It arranges the monitors as remembered on that PC." : "No arrangement is chosen yet."}</p>
    <p>{ONLY_HERE}</p>
  </Note>
);

/** The arrangement of the monitors that a scene puts back. */
function Here({ value, onValue }: Props) {
  const [now] = useKeptMonitors();
  const all = now?.kept ?? [];
  const own = all.find((one) => one.id === value);
  const options = all.map(({ id, title }) => ({ value: id, title }));
  return (
    <>
      {all.length > 0 && (
        <Line isWide label="Arrangement" hint={value ? undefined : "Required for this action."}>
          <Choice
            value={own ? value : ""}
            options={own ? options : [{ value: "", title: "Choose one" }, ...options]}
            onChange={({ target }) => target.value && onValue(target.value)}
          />
        </Line>
      )}
      {now && value && !own && (
        <Note>
          <p>This arrangement was deleted. The step fails until you choose another one.</p>
        </Note>
      )}
      {now && all.length === 0 && (
        <Note>
          <p>No arrangement is remembered yet. Do that in Screens, under Monitors of this PC.</p>
        </Note>
      )}
      <DesktopOff what="Changing the monitors" />
    </>
  );
}

export const ArrangementLine = isEditor ? Elsewhere : Here;

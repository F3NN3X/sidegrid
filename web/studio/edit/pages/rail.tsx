import type { Pinned, Screen } from "../../../formats/types.ts";
import { Group } from "../../../ui/details.tsx";
import { Segments } from "../../../ui/segments.tsx";
import { Switch } from "../../../ui/switch.tsx";
import { idsOf, newId } from "../../draw/ids.ts";
import type { Change, Doc } from "../../files/document.ts";
import { put } from "../../files/fields.ts";
import { Line } from "../../form/line.tsx";

type Edge = NonNullable<Pinned["edge"]>;
const EDGES: { value: Edge; title: string }[] = [
  { value: "left", title: "Left" },
  { value: "right", title: "Right" },
  { value: "top", title: "Top" },
  { value: "bottom", title: "Bottom" },
];
/** As the first screen has it, across its edge in px. */
const SIZE = 80;
/** As many pinned things as a screen can have. */
const MOST = 40;

/** What has the pages in it, whether it is shown or not. */
export const railOf = ({ pinned = [] }: Screen): Pinned | undefined =>
  pinned.find(({ rail = [] }) => rail.some((item) => "pages" in item));

const onRail =
  (change: (rail: Pinned) => Pinned): Change<Screen> =>
  (doc) => {
    const rail = railOf(doc);
    return rail && { ...doc, pinned: doc.pinned?.map((one) => (one === rail ? change(one) : one)) };
  };

/** Off it is still in the file, with all that is on it. */
export const showRail =
  (isOn: boolean): Change<Screen> =>
  (doc) => {
    if (railOf(doc)) return onRail((rail) => put(rail, "off", isOn ? undefined : true))(doc);
    const { pinned = [] } = doc;
    if (!isOn || pinned.length >= MOST) return undefined;
    const taken = idsOf(doc, "cards");
    const id = taken.has("rail") ? newId("rail", taken) : "rail";
    const rail: Pinned = { id, name: "Pages", edge: "left", mode: "room", size: SIZE, rail: [{ pages: true }] };
    return { ...doc, pinned: [...pinned, rail] };
  };

/** One that lay in cells of the page leaves them. */
export const setEdge = (edge: Edge) => onRail(({ at: _, ...rail }) => ({ ...rail, edge, size: rail.size ?? SIZE }));

/** The pages as a rail on the display: whether it is there, and on which edge. It is the same on every page. */
export function RailGroup({ file, screen }: { file: Doc<Screen>; screen: Screen }) {
  const rail = railOf(screen);
  const isOn = rail !== undefined && !rail.off;
  return (
    <Group title="Page rail of the whole screen">
      <Line label="Shown">
        <Switch checked={isOn} onChange={({ target }) => file.change(showRail(target.checked))} />
      </Line>
      {isOn && (
        <Line isTall label="Edge">
          <Segments options={EDGES} value={rail.edge} onValue={(edge) => file.change(setEdge(edge))} />
        </Line>
      )}
    </Group>
  );
}

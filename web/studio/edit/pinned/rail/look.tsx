import type { RailKey, RailPages } from "../../../../formats/types.ts";
import { Segments } from "../../../../ui/segments.tsx";
import { Switch } from "../../../../ui/switch.tsx";
import type { How } from "../../../files/document.ts";
import { put } from "../../../files/fields.ts";
import { Line } from "../../../form/line.tsx";

/** Changes what is on the rail, wherever it is by then. */
export type SetOne<T> = (change: (now: T) => T | undefined, how?: How) => void;

const SHAPES = [
  { value: "as-is", title: "As it is" },
  { value: "rounded", title: "Rounded" },
  { value: "circle", title: "Circle" },
] as const;
const PLATES = [
  { value: "none", title: "Nothing" },
  { value: "card", title: "A card" },
  { value: "contrast", title: "Contrast" },
] as const;

/** How a key is drawn, or those of all pages. */
export function Look<T extends RailPages | RailKey>({ item, setOne }: { item: T; setOne: SetOne<T> }) {
  const { labels = false, shape = "as-is", plate = "none" } = item;
  return (
    <>
      <Line label={"title" in item ? "Show its name" : "Show their names"}>
        <Switch
          checked={labels}
          onChange={({ target }) => setOne((now) => put(now, "labels", (target.checked || undefined) as T["labels"]))}
        />
      </Line>
      <Line isTall label="Shape">
        <Segments
          options={SHAPES}
          value={shape}
          onValue={(next) => setOne((now) => put(now, "shape", (next === "as-is" ? undefined : next) as T["shape"]))}
        />
      </Line>
      <Line isTall label="Behind the icon">
        <Segments
          options={PLATES}
          value={plate}
          onValue={(next) => setOne((now) => put(now, "plate", (next === "none" ? undefined : next) as T["plate"]))}
        />
      </Line>
    </>
  );
}

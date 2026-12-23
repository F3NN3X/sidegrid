import type { Island } from "../../../formats/types.ts";
import { Segments } from "../../../ui/segments.tsx";
import { Slider } from "../../../ui/slider.tsx";
import { Fold } from "../../form/fold.tsx";
import { Line } from "../../form/line.tsx";
import { FIRST, isUsual, setOne } from "./changes.ts";
import styles from "./island.module.css";
import type { Fields } from "./island.tsx";

const EDGES = [
  { value: "top", title: "Top" },
  { value: "bottom", title: "Bottom" },
  { value: "left", title: "Left" },
  { value: "right", title: "Right" },
] as const;
const SHAPES = [
  { value: "pill", title: "A pill" },
  { value: "notch", title: "Grows from the edge" },
] as const;
const ROOMS = [
  { value: "over", title: "Over the page" },
  { value: "own", title: "In space of its own" },
] as const;
const SIZES = [
  { value: "S", title: "Small" },
  { value: "M", title: "Medium" },
  { value: "L", title: "Large" },
] as const;

/** Where it is, and how large. */
export function PlacePart({ island, onIsland }: Fields) {
  const {
    edge = FIRST.edge,
    shape = FIRST.shape,
    size = FIRST.size,
    scale = FIRST.scale,
    offset = FIRST.offset,
  } = island;
  const set = <K extends keyof Island>(key: K, value: Island[K] | undefined, as?: string) =>
    onIsland(setOne(key, value), as === undefined ? undefined : { as });
  const reset = (key: keyof Island) => (isUsual(island, key) ? undefined : () => set(key, undefined));
  const percent = (next: number) => set("scale", next / 100, "scale");
  const px = (next: number) => set("offset", next, "offset");
  const isFloating = shape === "pill";
  const own = [!isUsual(island, "scale"), isFloating && !isUsual(island, "offset")].filter(Boolean).length;
  return (
    <>
      <div className={styles.fields}>
        <div className={styles.place}>
          <Line isTall label="On which edge" onReset={reset("edge")}>
            <Segments options={EDGES} value={edge} onValue={(next) => set("edge", next)} />
          </Line>
          <Line isTall label="Its shape" onReset={reset("shape")}>
            <Segments options={SHAPES} value={shape} onValue={(next) => set("shape", next)} />
          </Line>
          <Line isTall label="How large" onReset={reset("size")}>
            <Segments options={SIZES} value={size} onValue={(next) => set("size", next)} />
          </Line>
        </div>
        <Line
          isTall
          label="Over the page, or beside it"
          hint="In space of its own, the page is smaller and nothing lies under the island."
        >
          <Segments
            options={ROOMS}
            value={island.reserve ? "own" : "over"}
            onValue={(next) => set("reserve", next === "own")}
          />
        </Line>
      </div>
      <Fold id="island.place" title="More about its place" changed={own}>
        <Line label="Larger or smaller" onReset={reset("scale")}>
          <Slider
            value={Math.round(scale * 100)}
            min={80}
            max={150}
            step={5}
            unit="%"
            onDrag={percent}
            onValue={percent}
          />
        </Line>
        {isFloating && (
          <Line label="Away from the edge" onReset={reset("offset")}>
            <Slider value={offset} max={64} unit="px" onDrag={px} onValue={px} />
          </Line>
        )}
      </Fold>
    </>
  );
}

import { isClip } from "../../../engine/theme/clip.tsx";
import type { ScreenBackground } from "../../../formats/types.ts";
import { Segments } from "../../../ui/segments.tsx";
import { Slider } from "../../../ui/slider.tsx";
import { put } from "../../files/fields.ts";
import { Line } from "../../form/line.tsx";

/** Changes it. `as`: what of it is dragged. */
export type SetBack = (change: (back: ScreenBackground) => ScreenBackground, as?: string) => void;

const FITS = [
  { value: "cover", title: "Fill" },
  { value: "contain", title: "Fit" },
] as const;

interface NumberProps {
  label: string;
  value: number | undefined;
  max: number;
  unit: string;
  /** What it is when nobody says. That leaves the file. */
  usual?: number;
  onValue: (value: number | undefined) => void;
}

/** A number of a picture. */
export function Amount({ label, value, max, unit, usual = 0, onValue }: NumberProps) {
  const set = (next: number) => onValue(next === usual ? undefined : next);
  return (
    <Line label={label} onReset={value === undefined ? undefined : () => onValue(undefined)}>
      <Slider value={Math.round(value ?? usual)} max={max} unit={unit} onDrag={set} onValue={set} />
    </Line>
  );
}

/** How a picture lies behind the cards, and how much of it is seen. */
export function Lying({ back, set }: { back: ScreenBackground; set: SetBack }) {
  return (
    <>
      <Line label="Sizing">
        <Segments
          options={FITS}
          value={back.fit ?? "cover"}
          onValue={(fit) => set((now) => put(now, "fit", fit === "cover" ? undefined : fit))}
        />
      </Line>
      <Amount
        label="Darker"
        unit="%"
        max={100}
        value={back.dim}
        onValue={(dim) => set((now) => put(now, "dim", dim), "dim")}
      />
      <Amount
        label="Blur"
        unit="px"
        max={60}
        value={back.blur}
        onValue={(blur) => set((now) => put(now, "blur", blur), "blur")}
      />
    </>
  );
}

const MOTIONS = [
  { value: "still", title: "Still" },
  { value: "drift", title: "Drift" },
  { value: "zoom", title: "Zoom" },
] as const;

/** How it moves: a picture as a whole, and a video at its own pace too. */
export function Moving({ back, set }: { back: ScreenBackground; set: SetBack }) {
  return (
    <>
      <Line label="Motion">
        <Segments
          options={MOTIONS}
          value={back.motion ?? "still"}
          onValue={(motion) => set((now) => put(now, "motion", motion === "still" ? undefined : motion))}
        />
      </Line>
      {isClip(back.picture) && (
        <Line
          label="Speed"
          onReset={back.speed === undefined ? undefined : () => set((now) => put(now, "speed", undefined))}
        >
          <Slider
            value={Math.round((back.speed ?? 1) * 100)}
            min={10}
            max={200}
            step={10}
            unit="%"
            onDrag={(speed) => set((now) => put(now, "speed", speed === 100 ? undefined : speed / 100), "speed")}
            onValue={(speed) => set((now) => put(now, "speed", speed === 100 ? undefined : speed / 100), "speed")}
          />
        </Line>
      )}
    </>
  );
}

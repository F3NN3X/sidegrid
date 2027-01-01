import { USUAL } from "../../engine/actions/strokes.ts";
import type { Display, Displays, TouchTuning } from "../../formats/types.ts";
import { NumberField } from "../../ui/number.tsx";
import { Switch } from "../../ui/switch.tsx";
import type { Doc } from "../files/document.ts";
import type { FormAround } from "../form/around.tsx";
import { Fold } from "../form/fold.tsx";
import { Line } from "../form/line.tsx";
import { GesturesOf } from "./display-gestures.tsx";

type Put = (next: Partial<Display>) => void;

/** One that is on or off. What is as usual isn't written. */
export function Turn(given: {
  label: string;
  hint?: string;
  value: boolean | undefined;
  usual: boolean;
  onValue: (value: boolean | undefined) => void;
}) {
  const { label, hint, value, usual, onValue } = given;
  const isOther = value !== undefined && value !== usual;
  return (
    <Line label={label} hint={hint} onReset={isOther ? () => onValue(undefined) : undefined}>
      <Switch
        checked={value ?? usual}
        onChange={({ target }) => onValue(target.checked === usual ? undefined : target.checked)}
      />
    </Line>
  );
}

function Amount(given: {
  label: string;
  hint?: string;
  value: number | undefined;
  usual: number;
  min: number;
  max: number;
  onValue: (value: number | undefined) => void;
}) {
  const { label, hint, value, usual, min, max, onValue } = given;
  const isOther = value !== undefined && value !== usual;
  return (
    <Line
      label={label}
      hint={isOther ? `Usually ${usual}.` : hint}
      onReset={isOther ? () => onValue(undefined) : undefined}
    >
      <NumberField
        {...{ min, max }}
        value={value ?? usual}
        onValue={(next) => onValue(next === undefined || next === usual ? undefined : next)}
      />
    </Line>
  );
}

/** As many pictures a second as there are when nothing is said: see schemas/display.schema.json. */
const FPS = 60;

/** How fingers are read, with the ends each number has in schemas/touch-tuning.schema.json. */
const FINGERS = [
  { key: "slop", label: "Maximum tap movement (px)", min: 0, max: 100 },
  { key: "hold", label: "Hold duration (ms)", min: 150, max: 3000 },
  { key: "swipe", label: "Swipe distance (px)", min: 10, max: 1000 },
  { key: "flick", label: "Flick speed (px/s)", min: 50, max: 5000 },
  { key: "together", label: "Multi-touch interval (ms)", min: 0, max: 500 },
  {
    key: "predict",
    label: "Touch prediction (ms)",
    hint: "Affects only visual feedback, such as touch dots.",
    min: 0,
    max: 60,
  },
] as const;
const SHOWN = [
  { key: "dots", label: "Show dots under fingers" },
  { key: "strip", label: "Show detected gesture" },
  { key: "actions", label: "Show touch action" },
] as const;

const count = (all: object) => Object.values(all).filter((one) => one !== undefined).length;

function Fingers({ touch = {}, put }: { touch?: TouchTuning; put: Put }) {
  const { show = [], ...numbers } = touch;
  const change = (more: TouchTuning) => {
    const next = { ...touch, ...more };
    put({ touch: count(next) > 0 ? next : undefined });
  };
  const turn = (key: (typeof SHOWN)[number]["key"], isOn: boolean) => {
    const next = SHOWN.map((one) => one.key).filter((one) => (one === key ? isOn : (show as string[]).includes(one)));
    change({ show: next.length > 0 ? (next as TouchTuning["show"]) : undefined });
  };
  return (
    <Fold id="display.touch" title="Touch detection" changed={count(numbers) + show.length}>
      {FINGERS.map(({ key, ...rest }) => (
        <Amount
          key={key}
          {...rest}
          value={touch[key]}
          usual={USUAL[key]}
          onValue={(value) => change({ [key]: value })}
        />
      ))}
      {SHOWN.map(({ key, label }) => (
        <Turn
          key={key}
          label={label}
          value={(show as string[]).includes(key)}
          usual={false}
          onValue={(value) => turn(key, value === true)}
        />
      ))}
    </Fold>
  );
}

interface MoreProps {
  own: Display;
  put: Put;
  file: Doc<Displays>;
  /** Of the screen it shows. */
  pages: FormAround["pages"];
}

/** What few displays need. */
export function More({ own, put, file, pages }: MoreProps) {
  const { fps, glide, smooth, glow, refresh, touch, gestures } = own;
  return (
    <Fold
      id="display.more"
      title="More"
      help="displays/more"
      changed={count({ fps, glide, smooth, glow, refresh, touch, gestures })}
    >
      <Amount
        label="Frame rate limit (fps)"
        hint="Lower limits use less power but make motion less smooth."
        value={fps}
        usual={FPS}
        min={5}
        max={240}
        onValue={(fps) => put({ fps })}
      />
      <Turn label="Smooth gauges" value={glide} usual={true} onValue={(glide) => put({ glide })} />
      <Turn
        label="Smooth movement"
        hint="Graphs are curves that slide along, and gauges move evenly. A card can have its own."
        value={smooth}
        usual={false}
        onValue={(smooth) => put({ smooth })}
      />
      <Turn
        label="Graphs glow"
        hint="In supported themes."
        value={glow}
        usual={true}
        onValue={(glow) => put({ glow })}
      />
      <Turn
        label="Reload nightly"
        hint="Between 4 and 6 while idle."
        value={refresh}
        usual={true}
        onValue={(refresh) => put({ refresh })}
      />
      <GesturesOf own={own} file={file} pages={pages} />
      <Fingers touch={touch} put={put} />
    </Fold>
  );
}

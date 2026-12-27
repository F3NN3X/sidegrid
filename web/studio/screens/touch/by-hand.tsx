import { useState } from "react";
import type { Display, Displays, TouchPanel } from "../../../formats/types.ts";
import { Button, Buttons } from "../../../ui/button.tsx";
import { Note } from "../../../ui/note.tsx";
import { Segments } from "../../../ui/segments.tsx";
import { Switch } from "../../../ui/switch.tsx";
import type { Doc } from "../../files/document.ts";
import { Fold } from "../../form/fold.tsx";
import { Line } from "../../form/line.tsx";
import { idOf, socketOf } from "../../pick/touch/driver.tsx";
import type { Touchscreen } from "../../pick/touch/steps.ts";
import styles from "../../pick/touch/touch.module.css";
import { set } from "../changes.ts";

const TURNS = ["0", "90", "180", "270"].map((value) => ({ value, title: `${value}°` }));

interface Props {
  own: Display;
  panel: TouchPanel;
  /** The one that is plugged in. */
  its: Touchscreen | undefined;
  file: Doc<Displays>;
  /** Has only the four circles touched. Left out: nobody knows yet which touchscreens there are. */
  onFour?: () => void;
}

/** How the touchscreen lies over the display, for whoever knows it better than the circles. */
export function ByHand({ own, panel, its, file, onFour }: Props) {
  /** With the circles that were forgotten here. */
  const [before, setBefore] = useState<TouchPanel>();
  const { points, ...lay } = panel;
  /** The circles were touched while it lay as it did, so they go with every change. */
  const put = (more: Partial<TouchPanel>) => {
    if (points) setBefore(panel);
    file.change(set(own.id, { panel: { ...lay, ...more } }));
  };
  const isForgotten = before !== undefined && !points && before.port === panel.port && before.usb === panel.usb;
  const usb = its?.usb ?? panel.usb;
  return (
    <Fold id="display.panel" title="By hand" help="touch/by-hand">
      <Line label="Turned">
        <Segments
          label="Turned"
          options={TURNS}
          value={String(panel.turn ?? 0)}
          onValue={(turn) => put({ turn: Number(turn) as TouchPanel["turn"] })}
        />
      </Line>
      <Line label="Left and right are swapped">
        <Switch checked={panel.flipX === true} onChange={({ target }) => put({ flipX: target.checked || undefined })} />
      </Line>
      <Line label="Top and bottom are swapped">
        <Switch checked={panel.flipY === true} onChange={({ target }) => put({ flipY: target.checked || undefined })} />
      </Line>
      {points && (
        <span className={styles.lead}>
          Four circles say exactly where a touch is. They were touched as it lies now, so a change here forgets them.
        </span>
      )}
      {isForgotten && (
        <Note kind="status">
          <span>The four circles are forgotten. If touches land beside the finger, touch them again.</span>
          <Button onClick={() => file.change(set(own.id, { panel: before }))}>Undo</Button>
        </Note>
      )}
      <Buttons>
        <Button disabled={!onFour} onClick={onFour}>
          Only the four circles
        </Button>
        {points && <Button onClick={() => put({})}>Forget the four circles</Button>}
      </Buttons>
      <span className={styles.lead}>
        {usb && `USB ID ${idOf({ usb })}, `}socket {socketOf(panel)}
      </span>
    </Fold>
  );
}

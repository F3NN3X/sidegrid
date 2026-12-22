import { type FormEvent, useId, useState } from "react";
import type { WireMonitors } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { Dialog } from "../../../ui/dialog.tsx";
import { Field } from "../../../ui/field.tsx";
import type { MenuItem } from "../../../ui/menu.tsx";
import { NumberField } from "../../../ui/number.tsx";
import { useDisplays } from "../../frame/displays.ts";
import { ask } from "../../server.ts";
import type { Editing } from "../editing.ts";
import styles from "./shapes.module.css";

/** Another size that the screen is looked at in. */
export interface Shape {
  title: string;
  width: number;
  height: number;
}

const USUAL: Shape[] = [
  { title: "16:9", width: 1920, height: 1080 },
  { title: "Upright", width: 1080, height: 1920 },
];
/** As small and as large as a screen can be. */
const [LEAST, MOST] = [100, 16_384];

export const sizeOf = ({ width, height }: Omit<Shape, "title">) => `${width} × ${height}`;

async function monitors(): Promise<Shape[]> {
  const answer = await ask("/api/monitors").catch(() => undefined);
  const all = answer?.ok ? ((await answer.json()) as WireMonitors).monitors : [];
  return all.map(({ title, width, height }, i) => ({ title: title || `Monitor ${i + 1}`, width, height }));
}

/**
 * The sizes to choose from: the usual ones, those of the displays, which are what their screens are made for, and those of this PC's
 * monitors, which are asked for with `look`.
 */
export function useShapes({ screen, around }: Editing, shape: Shape | undefined, put: (shape?: Shape) => void) {
  const displays = useDisplays();
  const [own, setOwn] = useState<Shape[]>();
  const [isTyped, setTyped] = useState(false);
  const look = () => {
    if (own) return;
    setOwn([]);
    void monitors().then(setOwn);
  };
  const shown = (Array.isArray(displays) ? displays : []).flatMap(({ title, screen }): Shape[] => {
    const size = screen && around.screens.get(screen)?.doc?.size;
    return size ? [{ title, width: size.width, height: size.height }] : [];
  });
  const all: Shape[] = [];
  for (const one of [...USUAL, ...shown, ...(own ?? [])])
    if (![screen.size, ...all].some((other) => sizeOf(other) === sizeOf(one))) all.push(one);
  const isOf = (one: Shape) => shape !== undefined && sizeOf(shape) === sizeOf(one);
  const items: MenuItem[] = [
    { id: "own", title: `Its own, ${sizeOf(screen.size)}`, on: !shape, onChoose: () => put(undefined) },
    "line",
    ...all.map((one) => ({
      id: sizeOf(one),
      title: `${one.title}, ${sizeOf(one)}`,
      on: isOf(one),
      onChoose: () => put(one),
    })),
    {
      id: "another",
      title: "Another size…",
      on: shape !== undefined && !all.some(isOf),
      onChoose: () => setTyped(true),
    },
  ];
  const dialog = isTyped && (
    <Typed
      first={shape ?? { title: "", width: 1280, height: 720 }}
      onClose={() => setTyped(false)}
      onDone={(next) => {
        setTyped(false);
        put(sizeOf(next) === sizeOf(screen.size) ? undefined : next);
      }}
    />
  );
  return { items, look, dialog };
}

function Typed({ first, onClose, onDone }: { first: Shape; onClose: () => void; onDone: (shape: Shape) => void }) {
  const [size, setSize] = useState({ width: first.width, height: first.height });
  const form = useId();
  const submit = (event: FormEvent) => {
    event.preventDefault();
    onDone({ title: "", ...size });
  };
  const side = (key: "width" | "height", label: string) => (
    <Field label={label}>
      <NumberField
        value={size[key]}
        min={LEAST}
        max={MOST}
        onValue={(value) => setSize((now) => ({ ...now, [key]: Math.round(value ?? now[key]) }))}
      />
    </Field>
  );
  return (
    <Dialog
      title="Another size"
      onClose={onClose}
      foot={
        <>
          <Button onClick={onClose}>Cancel</Button>
          <Button kind="main" type="submit" form={form}>
            Show it
          </Button>
        </>
      }
    >
      <form id={form} className={styles.sides} onSubmit={submit}>
        {side("width", "Width (px)")}
        {side("height", "Height (px)")}
      </form>
    </Dialog>
  );
}

import { type FormEvent, useEffect, useId, useMemo, useState } from "react";
import type { WireMonitors } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { Dialog } from "../../../ui/dialog.tsx";
import { Field } from "../../../ui/field.tsx";
import type { MenuItem } from "../../../ui/menu.tsx";
import { NumberField } from "../../../ui/number.tsx";
import { MINE } from "../../files/whole.ts";
import { useDisplays } from "../../frame/displays.ts";
import { ResizeScreen } from "../../pick/screen/resize.tsx";
import { widgetsOf } from "../../pick/screen/starts.tsx";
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
  { title: "Portrait", width: 1080, height: 1920 },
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
 * monitors. They are asked for at once: a menu shows what is known when it opens.
 */
export function useShapes({ id, screen, around }: Editing, shape: Shape | undefined, put: (shape?: Shape) => void) {
  const displays = useDisplays();
  const [own, setOwn] = useState<Shape[]>([]);
  const [isTyped, setTyped] = useState(false);
  const [isResized, setResized] = useState(false);
  const widgets = useMemo(() => widgetsOf(around), [around]);
  useEffect(() => {
    let isOver = false;
    void monitors().then((all) => !isOver && setOwn(all));
    return () => {
      isOver = true;
    };
  }, []);
  const there = Array.isArray(displays) ? displays : [];
  const shown = there.flatMap(({ title, screen }): Shape[] => {
    const size = screen && around.screens.get(screen)?.doc?.size;
    return size ? [{ title, width: size.width, height: size.height }] : [];
  });
  const all: Shape[] = [];
  for (const one of [...USUAL, ...shown, ...own])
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
      title: "Custom size…",
      on: shape !== undefined && !all.some(isOf),
      onChoose: () => setTyped(true),
    },
    "line",
    { id: "resize", title: "Resize screen…", onChoose: () => setResized(true) },
  ];
  const dialog = isResized ? (
    <ResizeScreen
      id={id}
      widgets={widgets}
      shownOn={there.filter((one) => one.screen === MINE + id).map(({ title }) => title)}
      first={shape && { width: shape.width, height: shape.height }}
      onClose={() => setResized(false)}
      onDone={() => put(undefined)}
    />
  ) : (
    isTyped && (
      <Typed
        first={shape ?? { title: "", width: 1280, height: 720 }}
        onClose={() => setTyped(false)}
        onDone={(next) => {
          setTyped(false);
          put(sizeOf(next) === sizeOf(screen.size) ? undefined : next);
        }}
      />
    )
  );
  return { items, dialog };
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
      title="Custom size"
      onClose={onClose}
      foot={
        <>
          <Button onClick={onClose}>Cancel</Button>
          <Button kind="main" type="submit" form={form}>
            Preview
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

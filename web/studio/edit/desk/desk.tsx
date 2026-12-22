import { type CSSProperties, type PointerEvent, useEffect, useLayoutEffect, useRef, useState } from "react";
import { flushSync } from "react-dom";
import { Button } from "../../../ui/button.tsx";
import { Drawing } from "../../draw/drawing.tsx";
import { isTaken, useKeys } from "../../frame/keys.ts";
import { AddButton, PickerPanel } from "../add/panel.tsx";
import { focusSearch, usePicker } from "../add/picker.ts";
import type { Editing } from "../editing.ts";
import styles from "./desk.module.css";
import { Over, useDeskApi } from "./over.tsx";
import { useView } from "./view.ts";

/** So much one turn of the wheel zooms at most. */
const TURN = 60;
/** What the picker leaves free beside it. */
const RIM = 12;

/** Space moves the view for as long as it is down. A button that has the focus is pressed by it, but not a card that is chosen already. */
function useSpace(isOn: (down: boolean) => void) {
  useEffect(() => {
    const down = (event: KeyboardEvent) => {
      const button = (event.target as Element).closest?.("button");
      if (event.key !== " " || isTaken(event) || (button && !button.matches('[data-card][aria-pressed="true"]')))
        return;
      event.preventDefault();
      isOn(true);
    };
    const up = (event: Event) => (event.type === "blur" || (event as KeyboardEvent).key === " ") && isOn(false);
    window.addEventListener("keydown", down);
    window.addEventListener("keyup", up);
    window.addEventListener("blur", up);
    return () => {
      window.removeEventListener("keydown", down);
      window.removeEventListener("keyup", up);
      window.removeEventListener("blur", up);
    };
  }, [isOn]);
}

/** The canvas: the screen as large as its display and drawn smaller, with what can be chosen lying over it. */
export function Desk({ edit }: { edit: Editing }) {
  const { id, screen, page, drawn, choose } = edit;
  const { width, height } = screen.size;
  const box = useRef<HTMLDivElement>(null);
  const frame = useRef<HTMLDivElement>(null);
  const picker = usePicker(edit.around);
  const wide = picker.isOpen && picker.isPinned ? picker.side.width + RIM : 0;
  const { view, labels, beside, isFitted, zoom, step, move, fit } = useView(box, screen.size, wide);
  useLayoutEffect(() => {
    // What floats in the middle of the canvas goes to the middle of what is left of it.
    document.documentElement.style.setProperty("--beside", `${beside}px`);
    return () => {
      document.documentElement.style.removeProperty("--beside");
    };
  }, [beside]);
  const [isHand, setHand] = useState(false);
  const [isSpace, setSpace] = useState(false);
  /** Where the pointer was last while it moves the view. */
  const [from, setFrom] = useState<{ x: number; y: number }>();
  const desk = useDeskApi(edit, frame);
  useSpace(setSpace);
  const add = () => {
    flushSync(picker.open);
    focusSearch();
  };
  useKeys((event) => {
    const done = { "/": add, "0": event.ctrlKey && fit, "+": () => step(1), "-": () => step(-1) }[event.key];
    if (!done || event.altKey) return;
    event.preventDefault();
    done();
  });

  useEffect(() => {
    const node = box.current as HTMLDivElement;
    // Not from React, which can't stop the window from zooming.
    const turned = (event: WheelEvent) => {
      if (event.ctrlKey) {
        event.preventDefault();
        const { left, top } = node.getBoundingClientRect();
        const by = Math.exp(-Math.max(-TURN, Math.min(TURN, event.deltaY)) * 0.004);
        zoom((k) => k * by, { x: event.clientX - left, y: event.clientY - top });
      } else if (!isFitted) {
        event.preventDefault();
        const across = event.shiftKey ? event.deltaY : event.deltaX;
        move({ x: -across, y: event.shiftKey ? 0 : -event.deltaY });
      }
    };
    node.addEventListener("wheel", turned, { passive: false });
    return () => node.removeEventListener("wheel", turned);
  }, [zoom, move, isFitted]);

  /** Before any card hears of it: moving the view never chooses anything. */
  const pressed = (event: PointerEvent<HTMLDivElement>) => {
    const moves = event.button === 1 || (event.button === 0 && (isHand || isSpace));
    if (!moves) return event.button === 0 && event.target === event.currentTarget && choose(undefined);
    event.preventDefault();
    event.stopPropagation();
    event.currentTarget.setPointerCapture(event.pointerId);
    setFrom({ x: event.clientX, y: event.clientY });
  };
  const moved = ({ clientX: x, clientY: y }: PointerEvent) => {
    if (!from) return;
    move({ x: x - from.x, y: y - from.y });
    setFrom({ x, y });
  };
  const classes = [styles.desk, (isHand || isSpace) && styles.hand, from && styles.moving];
  const at = view && {
    left: view.x,
    top: view.y,
    width: width * view.k,
    height: height * view.k,
    "--k": view.k,
    ...labels,
  };
  return (
    <>
      <div
        ref={box}
        className={classes.filter(Boolean).join(" ")}
        onPointerDownCapture={pressed}
        onPointerMove={moved}
        onLostPointerCapture={() => setFrom(undefined)}
      >
        {at && (
          <div ref={frame} className={styles.frame} style={at as CSSProperties}>
            <p className={styles.plate}>
              <span>{page.title}</span>
              <span>{`${width} × ${height}`}</span>
            </p>
            <Drawing name={`mine/${id}`} drawn={drawn} page={page.id} />
            <div
              className={styles.over}
              onPointerDown={(event) => event.target === event.currentTarget && choose(undefined)}
            >
              <Over edit={edit} desk={desk} />
            </div>
          </div>
        )}
      </div>
      <div className={`${styles.bar} ${styles.tools}`}>
        <AddButton picker={picker} />
      </div>
      {picker.isOpen && <PickerPanel {...{ edit, desk, picker }} isBeside={beside > 0} />}
      {/* biome-ignore lint/a11y/noStaticElementInteractions: a press on the bar leaves the focus where it was, so the keys go on with that. */}
      <div className={`${styles.bar} ${styles.view}`} onMouseDown={(event) => event.preventDefault()}>
        <Button kind="bare" icon="pointer" tip="Choose" aria-pressed={!isHand} onClick={() => setHand(false)} />
        <Button
          kind="bare"
          icon="hand"
          tip="Move the view (hold Space)"
          aria-pressed={isHand}
          onClick={() => setHand(true)}
        />
        <i />
        <Button kind="bare" icon="minus" tip="Zoom out (-)" onClick={() => step(-1)} />
        <Button
          kind="bare"
          className={styles.zoom}
          tip="As large as there is room for (Ctrl+0)"
          aria-pressed={isFitted}
          onClick={fit}
        >
          {`${Math.round((view?.k ?? 1) * 100)} %`}
        </Button>
        <Button kind="bare" icon="plus" tip="Zoom in (+)" onClick={() => step(1)} />
      </div>
    </>
  );
}

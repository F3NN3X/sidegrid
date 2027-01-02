// What a display shows over its page while its touch is set up in the studio: a sentence, and a circle or a button to touch. It tells what
// was touched, and decides nothing. The words come from the studio, so they are the same there.
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { howIs } from "../../engine/actions/touchscreen.ts";
import type { WirePanel, WireSetupSaid, WireShowsSetup } from "../../formats/types.ts";
import { send } from "../server.ts";
import "./targets.css";
import { place as putWords } from "./words.ts";

const tell = (said: WireSetupSaid) => void send("/api/setup", said).catch(() => {});

interface Finger {
  at: [number, number];
  usb: boolean;
}

/** Tells each touch, once all its fingers are gone. One that is taken away, as when the touchscreen is pulled out, was none. */
function useTouches(step: string) {
  const pressed = useRef(false);
  const [dot, setDot] = useState<[number, number]>();
  useEffect(() => {
    const down = new Map<number, Finger>();
    let first: Finger | undefined;
    let most = 0;
    let isLost = false;
    const stop = new AbortController();
    const listening = { capture: true, passive: true, signal: stop.signal };
    const share = (part: number, whole: number) => Math.min(Math.max(part / whole, 0), 1);
    const came = ({ pointerType, pointerId, clientX, clientY, isTrusted }: PointerEvent) => {
      if (pointerType !== "touch") return;
      const finger: Finger = { at: [share(clientX, innerWidth), share(clientY, innerHeight)], usb: !isTrusted };
      if (down.size === 0) {
        [first, most, isLost, pressed.current] = [finger, 0, false, false];
      }
      down.set(pointerId, finger);
      most = Math.max(most, down.size);
      setDot(finger.at);
    };
    const went = (event: PointerEvent) => {
      if (!down.delete(event.pointerId)) return;
      isLost ||= event.type === "pointercancel";
      if (down.size > 0 || !first || isLost) return;
      const { at, usb } = first;
      const fingers = most;
      // The click comes after this.
      setTimeout(() => {
        if (!stop.signal.aborted)
          tell({ step, at, usb, fingers, pressed: pressed.current, size: [innerWidth, innerHeight] });
      });
    };
    addEventListener("pointerdown", came, listening);
    addEventListener("pointerup", went, listening);
    addEventListener("pointercancel", went, listening);
    return () => {
      stop.abort();
      setDot(undefined);
    };
  }, [step]);
  return { pressed, dot };
}

export function Targets({ show, panel }: { show: WireShowsSetup; panel?: WirePanel }) {
  const { step, say, about, at, button } = show;
  const { pressed, dot } = useTouches(step);
  const isElsewhere = panel?.state === "elsewhere";
  const text = isElsewhere ? howIs(panel) : about;
  const words = useRef<HTMLDivElement>(null);
  const [x, y] = at ?? [];
  // biome-ignore lint/correctness/useExhaustiveDependencies: other words take other room.
  useLayoutEffect(() => {
    const own = words.current;
    if (!own) return;
    const put = () => putWords(own, x === undefined || y === undefined ? undefined : [x, y]);
    put();
    addEventListener("resize", put);
    return () => removeEventListener("resize", put);
  }, [say, text, x, y, button]);
  const place = at && { left: `${at[0] * 100}%`, top: `${at[1] * 100}%` };
  return (
    <div className="targets" role="alert">
      <div ref={words} className="words">
        <div>
          <h1>{say}</h1>
          {text && <p>{text}</p>}
        </div>
      </div>
      {place && !button && <i key={step} className="circle" style={place} />}
      {place && button && (
        <button
          type="button"
          style={place}
          onClick={() => {
            pressed.current = true;
          }}
        >
          Test touch
        </button>
      )}
      {button && dot && <i className="dot" style={{ left: `${dot[0] * 100}%`, top: `${dot[1] * 100}%` }} />}
    </div>
  );
}

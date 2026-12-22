import { type CSSProperties, type KeyboardEvent, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { Size } from "../../../engine/grid/place.ts";
import { Button } from "../../../ui/button.tsx";
import { Choice } from "../../../ui/choice.tsx";
import { Segments } from "../../../ui/segments.tsx";
import { Drawing } from "../../draw/drawing.tsx";
import { type AsDisplay, useDrawn } from "../../draw/drawn.ts";
import { keysOf } from "../../frame/keys/list.ts";
import { Line } from "../../frame/title-line.tsx";
import type { Editing } from "../editing.ts";
import { onlySays } from "./only-says.ts";
import styles from "./preview.module.css";
import { TRYING, type Trying, useSource } from "./trying.ts";

/** A display with nothing set, but that its pages can be swiped. */
const SWIPED: AsDisplay = { dots: true };
/** Milliseconds that what a key would do is read in. */
const READ = 5000;
/** What is free round a screen that is made smaller, in px. */
const RIM = 24;

interface Props {
  edit: Editing;
  /** Another shape that it is looked at in. Left out: its own. */
  size?: Size;
  trying: Trying;
  onTrying: (trying: Trying) => void;
  onClose: () => void;
}

/** The screen alone in the window, as a display has it: it can be touched and swiped, and nothing of that is sent. */
export function Preview({ edit, size: other, trying, onTrying, onClose }: Props) {
  const { id, screen, around } = edit;
  const { width, height } = other ?? screen.size;
  const dialog = useRef<HTMLDialogElement>(null);
  const back = useRef<HTMLButtonElement>(null);
  const box = useRef<HTMLDivElement>(null);
  const [page, open] = useState(edit.page.id);
  const [isWhole, setWhole] = useState(true);
  const [room, setRoom] = useState<Size>();
  const [said, setSaid] = useState({ words: "" });
  const drawn = useDrawn(screen, SWIPED);
  const base = useSource(`mine/${id}`, trying, around.known);
  const now = useRef(edit);
  now.current = edit;
  const source = useMemo(
    () =>
      onlySays(base, {
        around: () => now.current.around,
        pages: () => now.current.screen.pages,
        open,
        // Another object each time, so the same words stay as long again.
        say: (words) => setSaid({ words }),
      }),
    [base],
  );

  useLayoutEffect(() => {
    const [own, before] = [dialog.current, document.activeElement];
    own?.showModal();
    back.current?.focus();
    return () => {
      own?.close();
      if (before instanceof HTMLElement && before.isConnected) before.focus();
    };
  }, []);
  useLayoutEffect(() => {
    const node = box.current as HTMLElement;
    const observer = new ResizeObserver(() => setRoom({ width: node.offsetWidth, height: node.offsetHeight }));
    observer.observe(node);
    return () => observer.disconnect();
  }, []);
  useEffect(() => {
    if (!said.words) return;
    const timer = setTimeout(() => setSaid({ words: "" }), READ);
    return () => clearTimeout(timer);
  }, [said]);

  /** What is open on the page closes first. The page only hears of the key while something on it has the focus. */
  const typed = (event: KeyboardEvent) => {
    const host = box.current?.querySelector(".host");
    if (event.key !== "Escape" || !host?.shadowRoot?.querySelector(".panel, .details")) return;
    event.preventDefault();
    if (!host.contains(event.target as Node))
      host.dispatchEvent(new globalThis.KeyboardEvent("keydown", { key: "Escape" }));
  };
  const fits = room && Math.min(1, (room.width - RIM * 2) / width, (room.height - RIM * 2) / height);
  const k = isWhole ? fits : 1;
  const title = screen.pages.find((one) => one.id === page)?.title ?? screen.pages[0].title;
  return (
    <dialog
      ref={dialog}
      aria-label="Preview"
      className={styles.preview}
      onKeyDownCapture={typed}
      onCancel={(event) => {
        event.preventDefault();
        onClose();
      }}
      // The browser closes it at a second Escape, whatever was said to the first.
      onClose={() => dialog.current?.isConnected && onClose()}
    >
      <Line>
        <div className={styles.line}>
          <b>Preview</b>
          <span className={styles.about}>{`${title} · ${width} × ${height} · Nothing is sent`}</span>
          <Choice
            aria-label="Values to try it with"
            className={styles.values}
            options={TRYING}
            value={trying}
            onChange={({ target }) => onTrying(target.value as Trying)}
          />
          <Segments
            label="How large it is"
            options={[
              { value: "whole", title: "Whole" },
              { value: "own", title: "100 %" },
            ]}
            value={isWhole ? "whole" : "own"}
            onValue={(value) => setWhole(value === "whole")}
          />
          <Button ref={back} icon="close" tip={`Back to Edit (${keysOf("close")})`} onClick={onClose}>
            Back to Edit
          </Button>
        </div>
      </Line>
      <div ref={box} className={styles.box}>
        {k !== undefined && drawn && (
          <div
            className={styles.screen}
            style={{ width: Math.floor(width * k), height: Math.floor(height * k), "--k": k } as CSSProperties}
          >
            <Drawing name={`mine/${id}`} drawn={drawn} page={page} size={other} source={source} isTouched />
          </div>
        )}
      </div>
      <p role="status" aria-label="What it would do" className={styles.said}>
        {said.words}
      </p>
    </dialog>
  );
}

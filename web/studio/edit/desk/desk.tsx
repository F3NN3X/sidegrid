import {
  type CSSProperties,
  type PointerEvent,
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { flushSync } from "react-dom";
import { Button } from "../../../ui/button.tsx";
import { Drawing } from "../../draw/drawing.tsx";
import edge from "../../draw/edge.module.css";
import { useSide } from "../../frame/edge.tsx";
import { keep, kept } from "../../frame/kept.ts";
import { isCtrl, isKey, isMore, keysOf } from "../../frame/keys/list.ts";
import { isTaken, useKeys } from "../../frame/keys.ts";
import { AddButton, PickerPanel } from "../add/panel.tsx";
import { CANVAS, focusSearch, usePicker } from "../add/picker.ts";
import type { Editing } from "../editing.ts";
import { CardList } from "../list/list.tsx";
import { seen } from "../pinned/items.ts";
import { useGroundMenu } from "../several/ground-menu.tsx";
import { useMarquee } from "../several/marquee.tsx";
import { placeOf, RIGHT } from "../several/menu.tsx";
import { TooSmallThere } from "../shapes/too-small.tsx";
import { TryButtons, TryLines, useMenus } from "../try/bar.tsx";
import type { Looked } from "../try/looked.ts";
import { useSource } from "../try/trying.ts";
import styles from "./desk.module.css";
import { Over, useDeskApi } from "./over.tsx";
import { useView } from "./view.ts";

/** So much one turn of the wheel zooms at most. */
const TURN = 60;
const NONE: ReadonlySet<string> = new Set();
/** A card that is less far from the top of the screen has its label over that, in px. */
const OVER_TOP = 32;
/** What the picker leaves free beside it. */
const RIM = 12;
/** What both bars at the bottom need beside each other. With less, what to preview is one button and not two. */
const BOTH = 480;
/** The list of what is on the page. */
const LIST = { name: "onpage", usual: [250], least: 190, most: 460 } as const;
/** What a press on the canvas does: it chooses one, or one more, or it moves the view. */
type Tool = "one" | "several" | "hand";

/** Space moves the view for as long as it is down. A button that has the focus is pressed by it, but not a card that is chosen already. */
function useSpace(isOn: (down: boolean) => void) {
  useEffect(() => {
    const down = (event: KeyboardEvent) => {
      const button = (event.target as Element).closest?.("button");
      if (!isKey(event, "pan") || isTaken(event) || (button && !button.matches('[data-card][aria-pressed="true"]')))
        return;
      event.preventDefault();
      isOn(true);
    };
    const up = (event: Event) => (event.type === "blur" || isKey(event as KeyboardEvent, "pan")) && isOn(false);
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

interface Props {
  edit: Editing;
  looked: Looked;
  /** The bar that lies over it at the top, once it is there. */
  above: HTMLElement | null;
  /** Whether the screen is there, with all that lies on it. */
  onDrawn: (isDrawn: boolean) => void;
}

/** The canvas: the screen as large as its display and drawn smaller, with what can be chosen lying over it. */
export function Desk({ edit, looked, above, onDrawn }: Props) {
  const { id, screen, page, isLayer, picked, drawn } = edit;
  const { trying, shape, isPreview } = looked;
  const { width, height } = shape ?? screen.size;
  const { grid } = screen;
  const size = `${width} × ${height}`;
  // Of what is pinned all is there on the canvas, also what a display shows only now and then. In another size it is as there.
  const isAll = isLayer && !shape;
  const swiped = picked.flatMap((card) => ((card as { drawer?: boolean }).drawer ? [card.id] : [])).join(" ");
  const canvas = useMemo(
    () =>
      isAll && drawn.own.screen
        ? { ...drawn, own: { ...drawn.own, screen: seen(drawn.own.screen, swiped.split(" ")) } }
        : drawn,
    [drawn, isAll, swiped],
  );
  const source = useSource(`mine/${id}`, trying, edit.around.known);
  const [small, setSmall] = useState(NONE);
  const box = useRef<HTMLDivElement>(null);
  const frame = useRef<HTMLDivElement>(null);
  const menus = useMenus();
  const picker = usePicker(edit.around);
  const listSide = useSide(LIST);
  const [isListed, setListed] = useState(() => kept(LIST.name) === "open");
  /** A press on the page closed the picker, and the page stays where it was pressed until it is fitted again. */
  const [isHeld, setHeld] = useState(false);
  const list = (isOpen: boolean) => {
    setListed(isOpen);
    keep(LIST.name, isOpen ? "open" : "");
    if (isOpen) setHeld(false);
    if (isOpen && picker.isOpen) picker.close();
  };
  const hold = useCallback(() => setHeld(true), []);
  // The picker has its place while it is open, and until the press that closed it is over: the list isn't as wide.
  const hasList = isListed && !picker.isOpen && !isHeld && !shape;
  useEffect(() => {
    if (!isHeld || !isListed) return;
    // The click comes after that.
    const over = () => setTimeout(() => setHeld(false));
    window.addEventListener("pointerup", over);
    window.addEventListener("pointercancel", over);
    return () => {
      window.removeEventListener("pointerup", over);
      window.removeEventListener("pointercancel", over);
    };
  }, [isHeld, isListed]);
  const own = hasList ? listSide : (picker.isOpen || isHeld) && !shape ? picker.side : undefined;
  const wide = own ? own.width + RIM : 0;
  const [under, setUnder] = useState<HTMLElement | null>(null);
  const { view, labels, top, room, beside, isFitted, zoom, step, move, see, ...inside } = useView(
    { box, above, under, wide },
    { width, height },
  );
  const { fit: fitInside } = inside;
  const isDrawn = view !== undefined;
  useEffect(() => {
    onDrawn(isDrawn);
    return () => onDrawn(false);
  }, [isDrawn, onDrawn]);
  const fit = useCallback(() => {
    setHeld(false);
    fitInside();
  }, [fitInside]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: another size begins as large as there is room for.
  useLayoutEffect(fit, [width, height]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: another page has nothing under the pointer.
  useLayoutEffect(() => setHeld(false), [page.id]);
  useLayoutEffect(() => {
    // Opened again it has its place anyway, and a view of the user's own stays where it is by itself.
    if (picker.isOpen || !isFitted) setHeld(false);
  }, [picker.isOpen, isFitted]);
  useLayoutEffect(() => {
    // What floats in the middle of the canvas goes to the middle of what is left of it.
    document.documentElement.style.setProperty("--picker-room", `${beside}px`);
    return () => {
      document.documentElement.style.removeProperty("--picker-room");
    };
  }, [beside]);
  const [tool, setTool] = useState<Tool>("one");
  const isHand = tool === "hand";
  const [isSpace, setSpace] = useState(false);
  /** Where the pointer was last while it moves the view. */
  const [from, setFrom] = useState<{ x: number; y: number }>();
  const desk = useDeskApi(edit, frame);
  /** The label of what is chosen lies where the name and the size of the screen are, and would cover a part of them. */
  const isLabelled =
    !shape && view && edit.picked.some((card) => (desk.boxes.get(card.id)?.top ?? Infinity) * view.k < OVER_TOP);
  useSpace(setSpace);
  const add = () => {
    flushSync(picker.open);
    focusSearch();
  };
  /** The card that has just come. */
  const [added, setAdded] = useState<{ card: string }>();
  const onAdded = useCallback((card: string) => setAdded({ card }), []);
  const come = useRef(() => {});
  come.current = () => {
    const box = added && desk.boxes.get(added.card);
    if (box) see(box);
  };
  // biome-ignore lint/correctness/useExhaustiveDependencies: once for each that comes, with the picker as it is after that.
  useLayoutEffect(() => come.current(), [added]);
  const ground = useGroundMenu(edit, { add, list: () => list(true) });
  const marquee = useMarquee(edit, desk);
  const openGround = useRef(ground.open);
  const isElsewhere = useRef(false);
  isElsewhere.current = shape !== undefined || isPreview;
  openGround.current = ground.open;
  useEffect(() => {
    // The menu key while nothing on the canvas has the focus. With the pointer the canvas hears of it itself.
    const asked = (event: globalThis.MouseEvent) => {
      // In another shape nothing of the page can be changed, and in Preview nothing at all.
      if (isElsewhere.current) return event.preventDefault();
      const isNowhere = document.activeElement?.matches("body, main") !== false;
      if (event.defaultPrevented || event.button === RIGHT || !isNowhere || !box.current) return;
      event.preventDefault();
      const { left, top, width, height } = box.current.getBoundingClientRect();
      const at = { x: left + width / 2, y: top + height / 2 };
      openGround.current({ left: at.x, right: at.x, top: at.y, bottom: at.y });
    };
    window.addEventListener("contextmenu", asked);
    return () => window.removeEventListener("contextmenu", asked);
  }, []);
  useKeys((event) => {
    if (document.querySelector("[data-all-pages]")) return;
    const done = (
      [
        ["add", !shape && add],
        ["fit", fit],
        ["zoomIn", () => step(1)],
        ["zoomOut", () => step(-1)],
      ] as const
    ).find(([id]) => isKey(event, id))?.[1];
    if (!done) return;
    event.preventDefault();
    done();
  });

  useEffect(() => {
    const node = box.current as HTMLDivElement;
    // Not from React, which can't stop the window from zooming.
    const turned = (event: WheelEvent) => {
      if (isCtrl(event)) {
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

  /** Beside every card. */
  const isFree = (target: EventTarget) => target === box.current || (target as Element).matches?.("[data-over]");
  /** Before any card hears of it: moving the view never chooses anything. */
  const pressed = (event: PointerEvent<HTMLDivElement>) => {
    const moves = event.button === 1 || (event.button === 0 && (isHand || isSpace));
    if (!moves) {
      if (event.button === 0 && !shape && isFree(event.target))
        marquee.begin(event, tool === "several" || isMore(event));
      return;
    }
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
  };
  return (
    <>
      {/* biome-ignore lint/a11y/noStaticElementInteractions: the keys do all of this too, wherever the focus is. */}
      <div
        ref={box}
        {...{ [CANVAS]: "" }}
        className={classes.filter(Boolean).join(" ")}
        onPointerDownCapture={pressed}
        onPointerMove={moved}
        onLostPointerCapture={() => setFrom(undefined)}
        // One that the keys lead to can lie out of a view of the user's own.
        onFocus={({ target }) => {
          const its = target.dataset.card && target.matches(":focus-visible") && desk.boxes.get(target.dataset.card);
          if (its) see(its);
        }}
        onContextMenu={(event) => {
          if (event.defaultPrevented) return;
          event.preventDefault();
          if (!shape && isFree(event.target)) ground.open(placeOf(event));
        }}
      >
        {at && (
          <div ref={frame} className={`${edge.edge} ${styles.frame}`} style={at as CSSProperties}>
            <p className={edge.plate} hidden={isLabelled}>
              <span>{isLayer ? `Pinned, over ${page.title}` : page.title}</span>
              <span>{shape ? size : `${size}, ${grid.columns} × ${grid.rows} cells`}</span>
            </p>
            {!isPreview && <Drawing name={`mine/${id}`} drawn={canvas} page={page.id} size={shape} source={source} />}
            <div data-over className={edge.over} style={labels as CSSProperties}>
              {shape ? (
                <TooSmallThere key={`${width} ${height}`} edit={edit} size={shape} frame={frame} told={setSmall} />
              ) : (
                <>
                  <Over edit={edit} desk={desk} adds={tool === "several"} framed={marquee.framed} />
                  {marquee.frame}
                </>
              )}
            </div>
          </div>
        )}
      </div>
      {hasList && (
        <CardList edit={edit} side={listSide} top={beside > 0 ? undefined : top} onClose={() => list(false)} />
      )}
      {ground.menu}
      {picker.isOpen && !shape && (
        <PickerPanel
          {...{ edit, desk, picker, onAdded }}
          onLeave={hold}
          isBeside={picker.isPinned && beside > 0}
          hasMoved={!picker.isPinned && beside > 0}
          top={beside > 0 ? undefined : top}
        />
      )}
      <div ref={setUnder} className={styles.foot}>
        <div className={styles.bars}>
          <div role="toolbar" aria-label="Add" data-part-of-window className={styles.bar} hidden={shape !== undefined}>
            <AddButton picker={picker} />
            <Button
              kind="bare"
              icon="list"
              tip={isLayer ? "Pinned items" : "Page contents"}
              aria-expanded={hasList}
              onClick={() => list(!hasList)}
            />
          </div>
          <div
            role="toolbar"
            aria-label="View"
            data-part-of-window
            className={styles.bar}
            // A press on the bar leaves the focus where it was, so the keys go on with that.
            onMouseDown={(event) => event.preventDefault()}
          >
            <Button
              kind="bare"
              icon="pointer"
              tip="Choose"
              aria-pressed={tool === "one"}
              onClick={() => setTool("one")}
            />
            <Button
              kind="bare"
              icon="several"
              tip="Select multiple (Ctrl+click)"
              aria-pressed={tool === "several"}
              onClick={() => setTool("several")}
            />
            <Button
              kind="bare"
              icon="hand"
              tip="Pan (hold Space)"
              aria-pressed={isHand}
              onClick={() => setTool("hand")}
            />
            <i />
            <Button kind="bare" icon="minus" tip={`Zoom out (${keysOf("zoomOut")})`} onClick={() => step(-1)} />
            <Button
              kind="bare"
              className={styles.zoom}
              tip={`Zoom to fit (${keysOf("fit")})`}
              aria-pressed={isFitted && !isHeld}
              onClick={fit}
            >
              {`${Math.round((view?.k ?? 1) * 100)} %`}
            </Button>
            <Button kind="bare" icon="plus" tip={`Zoom in (${keysOf("zoomIn")})`} onClick={() => step(1)} />
            <i />
            <TryButtons edit={edit} looked={looked} menus={menus} isOne={room !== undefined && room < BOTH} />
          </div>
        </div>
        <TryLines edit={edit} looked={looked} small={small} menus={menus} />
      </div>
    </>
  );
}

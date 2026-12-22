import {
  type ComponentType,
  type ReactNode,
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  useSyncExternalStore,
} from "react";
import { Button } from "../../ui/button.tsx";
import { Empty } from "../../ui/note.tsx";
import { Edge, useSide } from "../frame/edge.tsx";
import { onServer } from "../server.ts";
import { closeHelp, tearOff, useHelpIs } from "./open.ts";
import styles from "./panel.module.css";

const SIDE = { name: "help", usual: 380, least: 300, most: 640 };
/** What the rest keeps when Help is beside it, in px: as much as the smallest window has. With less, Help lies over it. */
const ROOM = 960;

const listen = (call: () => void) => {
  window.addEventListener("resize", call);
  return () => window.removeEventListener("resize", call);
};

type View = ComponentType<{ tools: ReactNode }>;
/** Once it is here it stays, whether the server does or not. */
let fetched: View | undefined;

/** The articles, and what shows them. They are fetched when Help is first opened. `tools`: what else is in the bar. */
export function Articles({ tools }: { tools: ReactNode }) {
  const [View, setView] = useState(() => fetched);
  const [isGone, setGone] = useState(false);
  const [times, setTimes] = useState(0);
  // biome-ignore lint/correctness/useExhaustiveDependencies: another time is another try.
  useEffect(() => {
    if (fetched) return;
    import("./view.tsx").then(
      (page) => {
        fetched = page.default;
        setView(() => page.default);
      },
      () => setGone(true),
    );
  }, [times]);
  const again = useCallback(() => setTimes((now) => now + 1), []);
  useEffect(() => (isGone ? onServer(again) : undefined), [isGone, again]);
  if (View) return <View tools={tools} />;
  return (
    <>
      <div className={styles.bar}>{tools}</div>
      {isGone && (
        <Empty icon="alert" title="Help can't be opened now">
          <p>Its articles come from the server, which doesn't answer. After that they are here without it too.</p>
          <Button onClick={again}>Try again</Button>
        </Empty>
      )}
    </>
  );
}

const tools = (
  <>
    <Button kind="bare" icon="window" tip="In a window of its own" onClick={tearOff} />
    <Button kind="bare" icon="close" tip="Close Help" onClick={closeHelp} />
  </>
);

/** Help at the right of the studio: beside the section where there is room, and over it in a small window. */
export function HelpPanel() {
  const is = useHelpIs();
  const side = useSide(SIDE);
  const isWide = useSyncExternalStore(listen, () => innerWidth - side.width >= ROOM);
  if (is === "shut") return null;
  if (is === "over") return <Over />;
  const setOpen = (open: boolean) => open || closeHelp();
  return (
    <div
      className={isWide ? styles.panel : `${styles.panel} ${styles.over}`}
      style={{ width: side.width }}
      data-side
      data-help-panel
      data-over={isWide ? undefined : ""}
    >
      <aside className={styles.card} aria-label="Help">
        <Articles tools={tools} />
      </aside>
      <Edge side={{ ...side, setOpen }} at="right" label="Width of Help" />
    </div>
  );
}

/** Over a dialog, which stays as it is under it. */
function Over() {
  const own = useRef<HTMLDialogElement>(null);
  /** An article takes the focus as it comes. Here before the dialog is shown, the browser would then give that to the first button. */
  const [isShown, setShown] = useState(false);
  useLayoutEffect(() => {
    const dialog = own.current;
    dialog?.showModal();
    setShown(true);
    return () => dialog?.close();
  }, []);
  return (
    <dialog
      ref={own}
      className={styles.dialog}
      aria-label="Help"
      closedby="closerequest"
      data-help-panel
      onCancel={(event) => {
        event.preventDefault();
        closeHelp();
      }}
    >
      {isShown && <Articles tools={<Button kind="bare" icon="close" tip="Close Help" onClick={closeHelp} />} />}
    </dialog>
  );
}

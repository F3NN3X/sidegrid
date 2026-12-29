import { type ReactNode, useEffect, useLayoutEffect, useState } from "react";
import { Button, Buttons } from "../../../ui/button.tsx";
import { Dialog } from "../../../ui/dialog.tsx";
import { newsSince } from "./news.ts";
import { UpdateQuestion } from "./question.tsx";
import { later, seen, useUpdate } from "./state.ts";
import styles from "./update.module.css";
import { Written } from "./written.tsx";

/** What came with this version, from its own changelog. */
function News({ from, onClose }: { from: string; onClose: () => void }) {
  const [text, setText] = useState<string>();
  useEffect(() => {
    import("../../../../CHANGELOG.md?raw").then(
      ({ default: all }) => setText(newsSince(all, from)),
      () => setText("Can't load release notes. Try Settings › About."),
    );
  }, [from]);
  return (
    <Dialog title="What's new" onClose={onClose}>
      {text && <Written text={text} />}
    </Dialog>
  );
}

/** The section can be scrolled on under it, so nothing of that is out of reach (frame/layout.module.css). */
export function Corner({ label, children }: { label: string; children: ReactNode }) {
  useLayoutEffect(() => {
    document.documentElement.dataset.corner = "";
    return () => {
      delete document.documentElement.dataset.corner;
    };
  }, []);
  return (
    <aside className={styles.card} role="status" aria-label={label}>
      {children}
    </aside>
  );
}

/** In a corner, in nobody's way: there is a newer version, or how the update went. `isAfterOnly`: where the first is said already. `instead`: what
 * is there when neither is. */
export function UpdateCard({ isAfterOnly, instead }: { isAfterOnly?: boolean; instead?: ReactNode }) {
  const update = useUpdate();
  const [isAsking, setAsking] = useState(false);
  const [from, setFrom] = useState<string>();
  if (from) return <News from={from} onClose={() => setFrom(undefined)} />;
  if (!update) return instead;
  const { found, after, version } = update;
  if (isAsking && found) return <UpdateQuestion update={update} onClose={() => setAsking(false)} />;
  if (after)
    return (
      <Corner label="The update">
        {after.done ? (
          <p>
            <b>Sidegrid was updated</b> to version {version}.
          </p>
        ) : (
          <p>
            <b>Update to {after.to} failed.</b> The installer {after.why ? "didn't start" : "stopped"}
            {after.why && ` · ${after.why}`}.{" "}
            {after.open
              ? "Some program files couldn't be restored yet. Quit and restart Sidegrid to finish."
              : `Sidegrid is still on ${version}. Retry in Settings › Updates.`}
          </p>
        )}
        <Buttons>
          <Button kind="bare" onClick={seen}>
            Close
          </Button>
          {after.done && (
            <Button
              onClick={() => {
                setFrom(after.from);
                void seen();
              }}
            >
              What's new
            </Button>
          )}
        </Buttons>
      </Corner>
    );
  if (!found || found.later || isAfterOnly) return instead;
  return (
    <Corner label="Update available">
      <p>
        <b>Version {found.version} is available.</b> Installed version {version}.
      </p>
      <Buttons>
        <Button kind="bare" onClick={later}>
          Later
        </Button>
        <Button onClick={() => setAsking(true)}>What's new</Button>
      </Buttons>
    </Corner>
  );
}

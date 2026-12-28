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
      () => setText("It can't be read now. Settings has it too, under About."),
    );
  }, [from]);
  return (
    <Dialog title="What is new" onClose={onClose}>
      {text && <Written text={text} />}
    </Dialog>
  );
}

/** The section can be scrolled on under it, so nothing of that is out of reach (frame/layout.module.css). */
function Corner({ label, children }: { label: string; children: ReactNode }) {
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

/** In a corner, in nobody's way: there is a newer version, or how the update went. `isAfterOnly`: where the first is said already. */
export function UpdateCard({ isAfterOnly }: { isAfterOnly?: boolean }) {
  const update = useUpdate();
  const [isAsking, setAsking] = useState(false);
  const [from, setFrom] = useState<string>();
  if (from) return <News from={from} onClose={() => setFrom(undefined)} />;
  if (!update) return null;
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
            <b>Sidegrid wasn't updated</b> to version {after.to}. The installer {after.why ? "didn't start" : "stopped"}
            {after.why && `: ${after.why}`}.{" "}
            {after.open
              ? "Some of its programs couldn't be put back yet. Quit Sidegrid and start it again to finish that."
              : `This is version ${version}, as it was.`}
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
              What is new
            </Button>
          )}
        </Buttons>
      </Corner>
    );
  if (!found || found.later || isAfterOnly) return null;
  return (
    <Corner label="An update">
      <p>
        <b>Version {found.version} is here.</b> You have {version}.
      </p>
      <Buttons>
        <Button kind="bare" onClick={later}>
          Later
        </Button>
        <Button onClick={() => setAsking(true)}>What is new</Button>
      </Buttons>
    </Corner>
  );
}

import { Button } from "../../../ui/button.tsx";
import type { IconName } from "../../../ui/icon.tsx";
import type { Editing } from "../editing.ts";
import { itemOf, onThe, pinNew, pinRail } from "./commands.ts";
import type { Edge } from "./items.ts";
import styles from "./pinned.module.css";

/** What most people pin, where it usually is. */
const READY: readonly { title: string; icon: IconName; widget: string; edge: Edge }[] = [
  { title: "Now playing", icon: "library", widget: "sidegrid/now-playing", edge: "bottom" },
  { title: "Agents", icon: "agents", widget: "sidegrid/agents", edge: "right" },
  { title: "Status bar", icon: "minus", widget: "sidegrid/strip", edge: "top" },
];

/** Ready-made things to pin, over the widgets. `onPinned` hears of the one that came. */
export function Ready({ edit, onPinned }: { edit: Editing; onPinned: (id: string) => void }) {
  const done = (id: string | undefined) => id !== undefined && onPinned(id);
  return (
    <div className={styles.ready}>
      <Button icon="dock" onClick={() => done(pinRail(edit))}>
        Page rail
      </Button>
      {READY.map(({ title, icon, widget, edge }) => (
        <Button
          key={title}
          icon={icon}
          onClick={() => done(pinNew(edit, itemOf({ widget, title }, onThe(edit, edge, widget))))}
        >
          {title}
        </Button>
      ))}
    </div>
  );
}

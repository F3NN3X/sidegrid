import { Icon } from "../../ui/icon.tsx";
import { go } from "./address.ts";
import { openSettings } from "./app.ts";
import styles from "./dock.module.css";
import { keysOf } from "./keys/list.ts";
import { SECTIONS } from "./sections.ts";

/** The sections as icons, down the left side, and Settings, which has a window of its own, at the foot. `joined`: the section's list grows out of it. */
export function Dock({ here, joined }: { here: string; joined: boolean }) {
  const on = SECTIONS.find(({ id }) => id === here)?.of ?? here;
  return (
    <nav className={joined ? `${styles.dock} ${styles.joined}` : styles.dock} aria-label="Sections">
      {SECTIONS.filter(({ of }) => !of).map(({ id, title, icon }) => (
        <button
          key={id}
          type="button"
          aria-label={title}
          aria-current={id === on ? "page" : undefined}
          data-tip={title}
          data-tip-side="right"
          onClick={() => id !== here && go(id)}
        >
          <Icon name={icon} />
        </button>
      ))}
      <button
        type="button"
        aria-label="Settings"
        aria-keyshortcuts="Control+,"
        data-tip={`Settings (${keysOf("settings")})`}
        data-tip-side="right"
        onClick={openSettings}
      >
        <Icon name="settings" />
      </button>
    </nav>
  );
}

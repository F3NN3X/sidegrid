import { Icon } from "../../ui/icon.tsx";
import { isEditor } from "../editor.ts";
import { closeHelp, openHelp, useHelpIs } from "../help/open.ts";
import { whereNow } from "../help/where.ts";
import { go } from "./address.ts";
import { useAlertsOn } from "./alerts-on.ts";
import { openSettings } from "./app.ts";
import styles from "./dock.module.css";
import { keysOf } from "./keys/list.ts";
import { useUpdates } from "./package-updates.ts";
import { isShut, SECTIONS } from "./sections.ts";

/** The sections as icons, down the left side, and Help and Settings, which are no sections, at the foot. `joined`: the section's list grows out of it. */
export function Dock({ here, joined }: { here: string; joined: boolean }) {
  const isHelp = useHelpIs() !== "shut";
  const on = SECTIONS.find(({ id }) => id === here)?.of ?? here;
  const wrong = useAlertsOn();
  const { waits = 0, stopped = 0 } = useUpdates() ?? {};
  const market = [stopped && `${stopped} stopped`, waits && `${waits} to update`].filter(Boolean).join(", ");
  return (
    <nav className={joined ? `${styles.dock} ${styles.joined}` : styles.dock} aria-label="Sections" data-part-of-window>
      {SECTIONS.filter(({ id, of }) => !of && !isShut(id)).map(({ id, title, icon }) => {
        const isMarket = id === "marketplace";
        const count = id === "rules" ? wrong : isMarket ? stopped + waits : 0;
        const name = count ? `${title}, ${isMarket ? market : `${count} active alerts`}` : title;
        return (
          <button
            key={id}
            type="button"
            aria-label={name}
            aria-current={id === on ? "page" : undefined}
            data-tip={name}
            data-tip-side="right"
            onClick={() => id !== here && go(id)}
          >
            <Icon name={icon} />
            {count > 0 && (
              <b className={isMarket && !stopped ? `${styles.badge} ${styles.quiet}` : styles.badge} aria-hidden="true">
                {count > 99 ? "99+" : count}
              </b>
            )}
          </button>
        );
      })}
      <hr />
      <button
        type="button"
        aria-label="Help"
        aria-keyshortcuts="F1"
        aria-expanded={isHelp}
        data-tip={`Help (${keysOf("help")})`}
        data-tip-side="right"
        onClick={() => (isHelp ? closeHelp() : openHelp(whereNow()))}
      >
        <Icon name="help" />
      </button>
      {!isEditor && (
        <button
          type="button"
          aria-label="Settings"
          aria-keyshortcuts="Control+,"
          data-tip={`Settings (${keysOf("settings")})`}
          data-tip-side="right"
          onClick={() => openSettings()}
        >
          <Icon name="settings" />
        </button>
      )}
    </nav>
  );
}

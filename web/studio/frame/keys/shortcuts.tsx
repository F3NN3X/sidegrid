import { Dialog } from "../../../ui/dialog.tsx";
import { SECTIONS } from "../sections.ts";
import { keysOf, PRESSES, SHORTCUTS, type Shortcut, type ShortcutId, type Where } from "./list.ts";
import styles from "./shortcuts.module.css";

const titleOf = (where: Where) =>
  where === "all" ? "Everywhere" : (SECTIONS.find(({ id }) => id === where)?.title ?? where);

const ALL: { keys: string; does: string; in: readonly Where[] }[] = [
  ...(Object.entries(SHORTCUTS) as [ShortcutId, Shortcut][]).map(([id, one]) => ({
    keys: keysOf(id),
    does: one.does,
    in: one.in,
  })),
  ...PRESSES,
];

/** Those of the section the user is in come first. */
export default function Shortcuts({ section, onClose }: { section: string; onClose: () => void }) {
  const places = [...new Set(ALL.flatMap((one) => one.in))];
  const here = places.filter((place) => place === section);
  return (
    <Dialog title="Shortcuts" isWide help="shortcuts" onClose={onClose}>
      {/* Where the browser begins: at the cross, its tip would lie over a line. React sets no attribute for it. */}
      <div className={styles.all} tabIndex={-1} ref={(node) => node?.setAttribute("autofocus", "")}>
        {[...here, ...places.filter((place) => place !== section)].map((place) => (
          <section key={place}>
            <h3>{titleOf(place)}</h3>
            <dl>
              {ALL.filter((one) => one.in.includes(place)).map((one) => (
                <div key={`${one.keys} ${one.does}`}>
                  <dt>{one.does}</dt>
                  <dd>
                    <kbd>{one.keys}</kbd>
                  </dd>
                </div>
              ))}
            </dl>
          </section>
        ))}
      </div>
    </Dialog>
  );
}

import { Button } from "../../ui/button.tsx";
import { useAround } from "../draw/around.ts";
import { go } from "../frame/address.ts";
import styles from "./uses.module.css";
import { placeOf, type Use } from "./words.ts";

/** What uses something, one under the other. `open`: a screen can be opened from here. */
export function Uses({ uses, open }: { uses: readonly Use[]; open?: boolean }) {
  const themes = useAround()?.themes;
  return (
    <ul className={styles.uses}>
      {uses.map((use) => {
        const { title, where } = placeOf(use, (name) => themes?.get(name)?.doc?.title);
        const { kind, id } = use;
        return (
          <li key={`${kind} ${id}`}>
            <span>
              <b>{title}</b>
              {where && <small>{where}</small>}
            </span>
            {open && kind === "screens" && id && (
              <Button aria-label={`Open ${title}`} onClick={() => go("edit", id)}>
                Open
              </Button>
            )}
          </li>
        );
      })}
    </ul>
  );
}

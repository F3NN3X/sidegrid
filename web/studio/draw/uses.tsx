import type { WireUse } from "../../formats/types.ts";
import { Button } from "../../ui/button.tsx";
import { go } from "../frame/address.ts";
import { useAround } from "./around.ts";
import styles from "./uses.module.css";

const listed = new Intl.ListFormat("en", { type: "conjunction" });

/** What uses a file, a value or a connection, and where in it. `themes`: what each theme is called. */
function placeOf(use: WireUse, themes: (name: string) => string | undefined): { title: string; where?: string } {
  const own = use.title ?? use.id ?? "";
  switch (use.kind) {
    case "screens": {
      const pages = [...new Set(use.pages ?? [])];
      const where = [...(use.everywhere ? ["every page"] : []), ...pages, ...(use.rules ? ["its rules"] : [])];
      return { title: use.template ? `${own} (a template)` : own, where: listed.format(where) };
    }
    case "widgets":
      return { title: own, where: "a widget of yours" };
    case "themes":
      return { title: own, where: "a theme of yours" };
    case "changes":
      return { title: themes(own) ?? own, where: "what you changed in this theme" };
    case "alerts":
      return use.id ? { title: own, where: "an alert" } : { title: "Alert appearance" };
    case "scenes":
      return use.id ? { title: own, where: "a scene" } : { title: "The scenes" };
    case "displays":
      return use.id ? { title: own, where: "multi-finger gestures on this display" } : { title: "The displays" };
    case "settings":
      return { title: "The settings" };
    case "connections":
      return { title: "The connections" };
    // The server can be newer than this window.
    default:
      return { title: own || "Something else of yours" };
  }
}

/** What uses something, one under the other. `open`: a screen can be opened from here. */
export function Uses({ uses, open }: { uses: readonly WireUse[]; open?: boolean }) {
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

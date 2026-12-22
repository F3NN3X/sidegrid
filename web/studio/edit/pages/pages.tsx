import { useLayoutEffect, useRef, useState } from "react";
import { drawIcon } from "../../../engine/icons/icon.tsx";
import type { AnyIcon, Page, Screen } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { Icon } from "../../../ui/icon.tsx";
import { Menu, type MenuItem } from "../../../ui/menu.tsx";
import { useDisplays } from "../../frame/displays.ts";
import { say } from "../../frame/messages.tsx";
import type { Editing } from "../editing.ts";
import { Rename } from "../rename.tsx";
import { addPage, LONGEST_TITLE, MOST_PAGES, movePage, railPage, removePage, renamePage } from "./changes.ts";
import styles from "./pages.module.css";

/** One by its name. A picture of the user's own isn't fetched for this. */
function PageIcon({ icon }: { icon?: AnyIcon }) {
  if (typeof icon !== "string" || /[./{]/.test(icon)) return null;
  return (
    <svg
      aria-hidden="true"
      ref={(node) => {
        if (node) drawIcon(node, icon, undefined);
      }}
    />
  );
}

const hasRail = ({ pinned = [] }: Screen) => pinned.some(({ rail = [] }) => rail.some((item) => "pages" in item));

/** What went with it, in words. */
function wentWith(id: string, { rules = [] }: Screen): string {
  const count = rules.filter((rule) => rule.page === id).length;
  return count === 0 ? "" : count === 1 ? " with the rule that shows it" : ` with the ${count} rules that show it`;
}

/** The pages of the screen, over it. Twice: rename. The right button: what else can be done with one. */
export function Pages({ edit }: { edit: Editing }) {
  const { id: own, file, screen, page, choose, show } = edit;
  const { pages } = screen;
  const displays = useDisplays();
  const tabs = useRef<HTMLFieldSetElement>(null);
  const [named, setNamed] = useState<string>();
  // Somebody else took it away. When it comes back, nobody is naming it any more.
  if (named !== undefined && !pages.some(({ id }) => id === named)) setNamed(undefined);
  /** The one that gets the focus back when it is there again. */
  const renamed = useRef<string>(undefined);
  const [asked, setAsked] = useState<{ page: Page; by: Element }>();
  const isOn = (id: string) =>
    Array.isArray(displays) &&
    displays.some((one) => one.connections > 0 && one.screen === `mine/${own}` && one.page === id);

  // The one that is shown can be seen, also among many. It fades out where there are more.
  // biome-ignore lint/correctness/useExhaustiveDependencies: another page, or another number of them.
  useLayoutEffect(() => {
    tabs.current?.querySelector("[aria-current]")?.scrollIntoView({ block: "nearest", inline: "center" });
  }, [page.id, pages.length]);
  useLayoutEffect(() => {
    const node = tabs.current as HTMLElement;
    const fade = () => {
      const left = node.scrollWidth - node.clientWidth - node.scrollLeft;
      node.toggleAttribute("data-before", node.scrollLeft > 1);
      node.toggleAttribute("data-after", left > 1);
    };
    const turned = (event: WheelEvent) => {
      if (node.scrollWidth <= node.clientWidth) return;
      event.preventDefault();
      node.scrollLeft += event.deltaY + event.deltaX;
    };
    const observer = new ResizeObserver(fade);
    observer.observe(node);
    for (const tab of node.children) observer.observe(tab);
    node.addEventListener("scroll", fade);
    node.addEventListener("wheel", turned, { passive: false });
    return () => {
      observer.disconnect();
      node.removeEventListener("scroll", fade);
      node.removeEventListener("wheel", turned);
    };
  });

  const add = () => {
    file.change(addPage);
    const made = file.state().doc?.pages.at(-1);
    if (made) show(made.id);
  };
  const remove = ({ id, title }: Page) => {
    const at = pages.findIndex((one) => one.id === id);
    const next = pages[at + 1] ?? pages[at - 1];
    if (id === page.id && next) show(next.id);
    file.change(removePage(id));
    say(`${title} removed${wentWith(id, screen)}. Ctrl+Z brings it back.`);
  };
  const itemsOf = (one: Page): MenuItem[] => {
    const at = pages.findIndex(({ id }) => id === one.id);
    const isInRail = one.rail !== false;
    const rail: MenuItem = {
      id: "rail",
      title: isInRail ? "Hide from the rail" : "Show in the rail",
      onChoose: () => file.change(railPage(one.id, !isInRail)),
    };
    return [
      { id: "name", title: "Rename", onChoose: () => setNamed(one.id) },
      { id: "left", title: "Move left", off: at <= 0, onChoose: () => file.change(movePage(one.id, -1)) },
      {
        id: "right",
        title: "Move right",
        off: at === pages.length - 1,
        onChoose: () => file.change(movePage(one.id, 1)),
      },
      ...(hasRail(screen) ? [rail] : []),
      "line",
      { id: "remove", title: "Remove", bad: true, off: pages.length < 2, onChoose: () => remove(one) },
    ];
  };

  return (
    <nav className={styles.pages} aria-label="Pages of the screen">
      <fieldset ref={tabs} className={styles.tabs}>
        {pages.map((one) =>
          one.id === named ? (
            <Rename
              key={one.id}
              label="Name of the page"
              title={one.title}
              longest={LONGEST_TITLE}
              className={styles.name}
              onName={(title) => file.change(renamePage(one.id, title))}
              onEnd={(byKey) => {
                if (byKey) renamed.current = one.id;
                setNamed(undefined);
              }}
            />
          ) : (
            <button
              key={one.id}
              ref={(tab) => {
                if (!tab || renamed.current !== one.id) return;
                renamed.current = undefined;
                tab.focus();
              }}
              type="button"
              aria-current={one.id === page.id ? "page" : undefined}
              data-tip="Twice: rename. Right button: more"
              onClick={() => (one.id === page.id ? choose(undefined) : show(one.id))}
              onDoubleClick={() => setNamed(one.id)}
              onContextMenu={(event) => {
                event.preventDefault();
                setAsked({ page: one, by: event.currentTarget });
              }}
            >
              <PageIcon icon={one.icon} />
              <span>{one.title}</span>
              {isOn(one.id) && (
                <span className={styles.shown} role="img" aria-label="On a display now">
                  <Icon name="monitor" />
                </span>
              )}
            </button>
          ),
        )}
      </fieldset>
      <Button kind="bare" icon="plus" tip="New page" disabled={pages.length >= MOST_PAGES} onClick={add} />
      {asked && (
        <Menu label={asked.page.title} by={asked.by} items={itemsOf(asked.page)} onClose={() => setAsked(undefined)} />
      )}
    </nav>
  );
}

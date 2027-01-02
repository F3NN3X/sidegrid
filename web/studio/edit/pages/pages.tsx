import { type KeyboardEvent, type MouseEvent, useCallback, useLayoutEffect, useRef, useState } from "react";
import { flushSync } from "react-dom";
import { pageOver, pagesUnder } from "../../../engine/grid/together.ts";
import { drawIcon } from "../../../engine/icons/icon.tsx";
import type { AnyIcon, Page, Screen } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import lines from "../../../ui/icon.module.css";
import { Icon } from "../../../ui/icon.tsx";
import { Menu, type MenuItem } from "../../../ui/menu.tsx";
import type { Place } from "../../../ui/pop.tsx";
import { Segments } from "../../../ui/segments.tsx";
import { useDisplays } from "../../frame/displays.ts";
import { isKey, keysOf } from "../../frame/keys/list.ts";
import { say } from "../../frame/messages.tsx";
import { useOffers, useUncover } from "../../frame/search/offers.ts";
import { learned } from "../../frame/tip.tsx";
import type { Editing } from "../editing.ts";
import { otherRailsOf, railOf, railTitle, railWith } from "../pinned/items.ts";
import { pagePart } from "../pinned/rail/changes.ts";
import { Rename } from "../rename.tsx";
import { placeOf } from "../several/menu.tsx";
import { AllPages } from "./all.tsx";
import { addPage, LONGEST_TITLE, listed, MOST_PAGES, movePage, railPage, removePage, renamePage } from "./changes.ts";
import { ChoosePages } from "./choose.tsx";
import { newInGroup, takeOutOf } from "./grouping.ts";
import { isFirst, isGrouped, keysWith } from "./groups.ts";
import { useKeysNote } from "./keys-note.tsx";
import styles from "./pages.module.css";
import { usePull } from "./pull.tsx";

/** One by its name. A picture of the user's own isn't fetched for this. */
function PageIcon({ icon }: { icon?: AnyIcon }) {
  if (typeof icon !== "string" || /[./{]/.test(icon)) return null;
  return (
    <svg
      className={lines.icon}
      aria-hidden="true"
      ref={(node) => {
        if (node) drawIcon(node, icon, undefined);
      }}
    />
  );
}

/** What went with it, in words. */
function wentWith(page: Page, { rules = [], pages }: Screen): string {
  const count = rules.filter((rule) => rule.page === page.id).length;
  const rule =
    count === 0 ? "" : count === 1 ? " with the rule that shows it" : ` with the ${count} rules that show it`;
  const under = pagesUnder(page, pages).length;
  const left = under === 1 ? " The other page of its group stands" : ` The other ${under} pages of its group stand`;
  return `${rule}.${under === 0 ? "" : `${left} by ${under === 1 ? "itself" : "themselves"} now.`}`;
}

/** What the canvas is about: one page, or what is there on all of them. */
const PARTS = [
  { value: "page", title: "Page" },
  { value: "pinned", title: "Pinned" },
] as const;

/**
 * The pages of the screen, over it. Twice: rename. The right button: what else can be done with one. `onHead` is given the row and what
 * stands under that, to be measured.
 */
export function Pages({ edit, onHead }: { edit: Editing; onHead: (head: HTMLElement | null) => void }) {
  const { id: own, file, screen, page, isLayer, choose, show, toLayer, toPart } = edit;
  const { pages } = screen;
  const displays = useDisplays();
  const tabs = useRef<HTMLFieldSetElement>(null);
  const [named, setNamed] = useState<string>();
  const [isAll, setAll] = useState(false);
  const opener = useRef<HTMLButtonElement>(null);
  const closeAll = useCallback(() => {
    // First what they lay over can be reached again.
    flushSync(() => setAll(false));
    opener.current?.focus();
  }, []);
  useUncover(useCallback(() => setAll(false), []));
  const pull = usePull(edit, tabs, { isRow: true });
  const note = useKeysNote(edit, isAll);
  /** The page whose group is being chosen. */
  const [grouped, setGrouped] = useState<string>();
  const asking = pages.find(({ id }) => id === grouped);
  // One that comes into a group or out of it is drawn anew, so it loses the focus.
  const outOf = (id: string) => {
    if (takeOutOf(edit, [id])) next.current = id;
  };
  const over = pageOver(page, pages);
  const canGroup = pages.length > 1;
  const isFull = pages.length >= MOST_PAGES;
  const pageRail = railOf(screen);
  const hasRail = pageRail !== undefined && !pageRail.off;
  useOffers([
    ...(canGroup
      ? [
          {
            title: isGrouped(page, pages)
              ? `Choose the pages of the group ${(over ?? page).title}`
              : "Add page to group",
            run: () => setGrouped(page.id),
          },
        ]
      : []),
    ...(isFull
      ? []
      : [
          {
            title: isGrouped(page, pages) ? "New page in this group" : `New page in a group with ${page.title}`,
            run: () => newInGroup(edit, page),
          },
        ]),
    ...(over ? [{ title: `Take ${page.title} out of the group ${over.title}`, run: () => outOf(page.id) }] : []),
    ...(hasRail ? [{ title: "Edit page rail", run: () => toPart(pageRail.id) }] : []),
    ...otherRailsOf(screen)
      .filter(({ off }) => !off)
      .map((one) => ({
        title: `Change ${one.name || `the ${railTitle(one, screen).toLowerCase()}`}`,
        run: () => toPart(one.id),
      })),
  ]);
  // Somebody else took it away. When it comes back, nobody is naming it any more.
  if (named !== undefined && !pages.some(({ id }) => id === named)) setNamed(undefined);
  /** The one that gets the focus back when it is there again, or has been moved. */
  const next = useRef<string>(undefined);
  const nav = useRef<HTMLElement>(null);
  useLayoutEffect(() => {
    if (next.current === undefined) return;
    const found = [...(nav.current?.querySelectorAll<HTMLElement>(`[data-page="${CSS.escape(next.current)}"]`) ?? [])];
    // With all pages open there are two, and the last one is that in the pictures.
    const to = found.at(-1);
    if (!to) return;
    next.current = undefined;
    to.focus();
  });
  const [asked, setAsked] = useState<{ page: Page; by: Element | Place }>();
  const isOn = (id: string) =>
    Array.isArray(displays) &&
    displays.some((one) => one.connections > 0 && one.screen === `mine/${own}` && one.page === id);

  // The one that is shown can be seen, also among many, and when the row gets narrower. It fades out where there are more.
  const reveal = useCallback(() => {
    tabs.current?.querySelector("[aria-current]")?.scrollIntoView({ block: "nearest", inline: "center" });
  }, []);
  /** How wide the row was when that was done last. */
  const wide = useRef(0);
  // biome-ignore lint/correctness/useExhaustiveDependencies: another page, or another number of them.
  useLayoutEffect(reveal, [page.id, pages.length]);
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
    const observer = new ResizeObserver(() => {
      if (wide.current !== node.clientWidth) reveal();
      wide.current = node.clientWidth;
      fade();
    });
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
  const remove = (gone: Page) => {
    const { id, title } = gone;
    const at = pages.findIndex((one) => one.id === id);
    const next = pages[at + 1] ?? pages[at - 1];
    if (id === page.id && next) show(next.id);
    file.change(removePage(id));
    say(`${title} removed${wentWith(gone, screen)} Ctrl+Z brings it back.`);
  };
  const move = (id: string, by: 1 | -1) => {
    if (!movePage(id, by)(screen)) return;
    file.change(movePage(id, by));
    learned("pages");
    // What is moved among others loses the focus.
    next.current = id;
  };
  const typed = (one: Page, event: KeyboardEvent) => {
    const by = isKey(event, "pageLeft") ? -1 : isKey(event, "pageRight") ? 1 : undefined;
    if (!isKey(event, "renamePage") && !by) return;
    event.preventDefault();
    if (by) move(one.id, by);
    else setNamed(one.id);
  };
  const ask = (page: Page, event: MouseEvent) => {
    event.preventDefault();
    setAsked({ page, by: event.type === "contextmenu" ? placeOf(event) : event.currentTarget });
  };
  const field = (one: Page) => (
    <Rename
      key={one.id}
      label="Page name"
      title={one.title}
      longest={LONGEST_TITLE}
      className={styles.name}
      onName={(title) => file.change(renamePage(one.id, title))}
      onEnd={(byKey) => {
        if (byKey) next.current = one.id;
        setNamed(undefined);
      }}
    />
  );
  const inside = (one: Page) => (
    <>
      <PageIcon icon={one.icon} />
      <span className={styles.title}>{one.title}</span>
      {isOn(one.id) && (
        <span className={styles.shown} role="img" aria-label="On a display now">
          <Icon name="monitor" />
        </span>
      )}
    </>
  );
  /** On a rail for the pages that belong together its key is only there while one of them is shown. */
  const openKey = (rail: string, one: Page) => {
    if (one.id !== page.id && pageOver(one, pages)) show(one.id);
    toPart(rail, pagePart(one.id));
  };
  const itemsOf = (one: Page): MenuItem[] => {
    const [toLeft, toRight] = ([-1, 1] as const).map((by) => movePage(one.id, by)(screen) !== undefined);
    const own = railWith(screen, one);
    const isInRail = one.rail !== false;
    const rail: MenuItem = {
      id: "rail",
      title: `${isInRail ? "Hide from" : "Show in"} ${keysWith(one, pages)}`,
      onChoose: () => file.change(railPage(one.id, !isInRail)),
    };
    return [
      { id: "name", title: "Rename", icon: "edit", keys: keysOf("renamePage"), onChoose: () => setNamed(one.id) },
      { id: "left", title: "Move left", keys: keysOf("pageLeft"), off: !toLeft, onChoose: () => move(one.id, -1) },
      {
        id: "right",
        title: "Move right",
        keys: keysOf("pageRight"),
        off: !toRight,
        onChoose: () => move(one.id, 1),
      },
      ...(own && !own.off
        ? [rail, ...(isInRail ? [{ id: "key", title: "Edit button…", onChoose: () => openKey(own.id, one) }] : [])]
        : []),
      "line",
      {
        id: "group",
        title: isGrouped(one, pages) ? "Choose group pages…" : "Add to group…",
        off: !canGroup,
        onChoose: () => setGrouped(one.id),
      },
      {
        id: "new",
        title: isGrouped(one, pages) ? "New page in this group" : "New page in a group with this one",
        off: isFull,
        onChoose: () => newInGroup(edit, one),
      },
      ...(pageOver(one, pages) ? [{ id: "out", title: "Remove from group", onChoose: () => outOf(one.id) }] : []),
      "line",
      { id: "remove", title: "Remove", icon: "trash", bad: true, off: pages.length < 2, onChoose: () => remove(one) },
    ];
  };

  const tab = (one: Page) => {
    const { line, side, into } = pull.marks;
    if (one.id === named && !isAll) return field(one);
    const isAlone = !isFirst(one, pages);
    return (
      <button
        key={one.id}
        type="button"
        data-page={one.id}
        aria-current={one.id === page.id ? "page" : undefined}
        // It would lie over the note, which comes under a pointer that has just let go.
        data-tip={
          note ? undefined : "Double-click to rename. Right-click for options. Drag onto another page to group."
        }
        // Of a group these are at the whole of it.
        data-mark={isAlone && line === one.id ? side : undefined}
        data-into={(isAlone && into === one.id) || undefined}
        data-carried={(isAlone && pull.id === one.id) || undefined}
        onPointerDown={(event) =>
          pull.begin(one, event, () => {
            next.current = one.id;
          })
        }
        onClick={() => (one.id === page.id ? choose(undefined) : show(one.id))}
        onDoubleClick={() => setNamed(one.id)}
        onKeyDown={(event) => typed(one, event)}
        onContextMenu={(event) => ask(one, event)}
      >
        {inside(one)}
      </button>
    );
  };

  return (
    <nav ref={nav} aria-label="Screen pages" data-part-of-window>
      <div ref={onHead} className={styles.head}>
        <div className={styles.pages}>
          <fieldset
            ref={tabs}
            className={styles.tabs}
            // The browser leaves one that is seen in part where it is.
            onFocus={({ target }) =>
              target.matches(":focus-visible") && target.scrollIntoView({ block: "nearest", inline: "center" })
            }
          >
            {listed(pages).map((one) =>
              isFirst(one, pages) ? (
                <fieldset
                  key={`group ${one.id}`}
                  className={styles.group}
                  aria-label={`Group ${one.title}, ${pagesUnder(one, pages).length + 1} pages`}
                  data-mark={pull.marks.line === one.id ? pull.marks.side : undefined}
                  data-into={pull.marks.into === one.id || undefined}
                  data-carried={pull.id === one.id || undefined}
                >
                  {[one, ...pagesUnder(one, pages)].map(tab)}
                </fieldset>
              ) : (
                tab(one)
              ),
            )}
          </fieldset>
          <Button
            kind="bare"
            icon="plus"
            tip={pages.length < MOST_PAGES ? "New page" : `A screen has ${MOST_PAGES} pages at most`}
            disabled={pages.length >= MOST_PAGES}
            onClick={add}
          />
          <Button
            ref={opener}
            kind="bare"
            icon="screens"
            tip="All pages"
            aria-expanded={isAll}
            onClick={() => {
              // What is chosen on the canvas isn't seen while they are there.
              choose(undefined);
              setAll(true);
            }}
          />
          <Segments
            label="Changes"
            options={PARTS}
            value={isLayer ? "pinned" : "page"}
            onValue={(part) => (part === "pinned") !== isLayer && toLayer(!isLayer)}
          />
        </div>
        {!isAll && note}
      </div>
      {isAll && (
        <AllPages
          edit={edit}
          onClose={closeAll}
          onMore={ask}
          onKeyDown={typed}
          nameOf={(one) => (one.id === named ? field(one) : <span>{inside(one)}</span>)}
        />
      )}
      {isAll && note}
      {!isAll && pull.hint}
      {asking && (
        <ChoosePages
          edit={edit}
          page={asking}
          onClose={(isDone) => {
            if (isDone) next.current = asking.id;
            setGrouped(undefined);
          }}
        />
      )}
      {asked && (
        <Menu label={asked.page.title} by={asked.by} items={itemsOf(asked.page)} onClose={() => setAsked(undefined)} />
      )}
    </nav>
  );
}

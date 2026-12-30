import { Fragment, type KeyboardEvent, useEffect, useRef, useState } from "react";
import type { WirePackage } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { Choice } from "../../../ui/choice.tsx";
import { Text } from "../../../ui/field.tsx";
import { Empty, Note } from "../../../ui/note.tsx";
import { Rows } from "../../../ui/rows.tsx";
import { Segments } from "../../../ui/segments.tsx";
import { replace } from "../../frame/address.ts";
import { PackageQuestion } from "../../frame/open/package-question.tsx";
import { Why } from "../../frame/open/why.tsx";
import { beside } from "../../pick/beside.ts";
import { ask } from "../../server.ts";
import type { Here } from "../packages.ts";
import { KINDS } from "../words.ts";
import { found, grouped, type Held, type Item, kindsOf, SORTS, type Sort } from "./find.ts";
import styles from "./installed.module.css";
import { News } from "./news.tsx";
import { Package } from "./package.tsx";
import { Tiles } from "./tiles.tsx";
import type { Handling } from "./use-handling.ts";
import { type Shown, VIEWS, type View } from "./use-shown.ts";
import { Ways } from "./ways.tsx";

const ALL = "all";

interface Props {
  here: Here & { packages: WirePackage[] };
  handling: Handling;
  shown: Shown;
  /** The one that is chosen, or that somebody was sent here for. */
  asked: string | undefined;
}

/** What is installed, as pictures, as lines or with all there is to say of each, and installing it from a file or a folder. */
export function Installed({ here: { packages, unread }, handling, shown, asked }: Props) {
  const { updates, offer, said, busy, act, install, cancel, itemOf, wholeOf } = handling;
  const { view, sort } = shown;
  const box = useRef<HTMLElement>(null);
  const isWhole = view === "details";
  // One alone needs no looking for.
  const isMany = packages.length > 1;
  const [typed, kind] = isMany ? [shown.typed, shown.kind] : ["", undefined];

  const items = packages.map(itemOf);
  const some = found(items, typed, kind, sort);
  /** Those that are in use in Details, with the group they were in then. */
  const [held, setHeld] = useState<Held>(new Map());
  const hold = (id: string, group: string, isUsed: boolean) =>
    setHeld((before) => {
      const others = [...before].filter(([one]) => one !== id);
      return new Map(isUsed ? [...others, [id, group]] : others);
    });
  const groups = grouped(some, held);
  const inOrder = groups.flatMap((group) => group.items.map(({ own }) => own.id));

  // What was asked about one isn't there any more when somebody comes back.
  const leave = useRef(cancel);
  leave.current = cancel;
  useEffect(() => () => leave.current(), []);

  /** Why something wasn't done: it is said above all of them, and what was pressed can be far down. */
  const no = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (said) no.current?.scrollIntoView({ block: "nearest" });
  }, [said]);

  // Somebody can be sent here for one that isn't among those that are shown.
  const isHidden = asked !== undefined && packages.some(({ id }) => id === asked) && !inOrder.includes(asked);
  // biome-ignore lint/correctness/useExhaustiveDependencies: once for each that is asked for. What is typed after that counts.
  useEffect(() => {
    if (isHidden) shown.setAll();
  }, [asked]);

  const tileOf = (id: string) => box.current?.querySelector<HTMLElement>(`[data-package="${CSS.escape(id)}"]`);
  // With the details beside them the others have less room, and it can be far down.
  // biome-ignore lint/correctness/useExhaustiveDependencies: when another one is chosen, or they lie in another way.
  useEffect(() => {
    if (asked !== undefined) tileOf(asked)?.scrollIntoView({ block: "nearest" });
  }, [asked, view]);

  /** The one that was chosen last, and where it was among the others. */
  const last = useRef<{ id: string; at: number }>(undefined);
  if (asked !== undefined && inOrder.includes(asked)) last.current = { id: asked, at: inOrder.indexOf(asked) };
  const isGone = last.current !== undefined && !packages.some(({ id }) => id === last.current?.id);
  const before = useRef(asked);
  // The keys go on from it when the details are closed, and from the next one when it was removed.
  // biome-ignore lint/correctness/useExhaustiveDependencies: only then. In another order nothing has the focus that hadn't.
  useEffect(() => {
    const isClosed = before.current !== undefined && asked === undefined;
    before.current = asked;
    if (asked !== undefined || !last.current || !(isClosed || isGone)) return;
    const { id, at } = last.current;
    if (isGone) last.current = undefined;
    if (!document.activeElement?.matches("body, main")) return;
    const next = inOrder.includes(id) ? id : inOrder[Math.min(at, inOrder.length - 1)];
    if (next !== undefined) tileOf(next)?.focus();
  }, [asked, isGone]);
  const first = [asked, last.current?.id].find((id) => id !== undefined && inOrder.includes(id)) ?? inOrder[0];

  const onChoose = (id: string) => replace("marketplace", "installed", id);
  const onView = (next: View) => {
    // Nobody who only looks at them in another way is asking for one.
    if (isWhole) replace("marketplace", "installed");
    shown.setView(next);
  };

  const onKeyDown = (event: KeyboardEvent) => {
    // This key is for what is being composed.
    if (event.nativeEvent.isComposing) return;
    const from = event.target as HTMLElement;
    const tiles = [...(box.current?.querySelectorAll<HTMLElement>("[data-package]") ?? [])];
    const search = box.current?.querySelector<HTMLElement>("input[type=search]");
    if (tiles.length === 0) return;
    if (from === search) {
      if (event.key === "Enter" && inOrder[0]) onChoose(inOrder[0]);
      else if (event.key === "ArrowDown") tiles[0]?.focus();
      else return;
    } else {
      if (!event.key.startsWith("Arrow") || !tiles.includes(from)) return;
      const next = beside(tiles, from, event.key);
      // Up from the first ones is the search again.
      if (next) next.focus();
      else if (event.key === "ArrowUp") search?.focus();
    }
    event.preventDefault();
  };

  const countOf = (id: string) => items.filter((item) => kindsOf(item).includes(id)).length;
  const kinds = [
    { value: ALL, title: `All ${items.length}` },
    ...KINDS.map(({ id, title }) => ({ value: id, title: `${title} ${countOf(id)}`, count: countOf(id) }))
      // The one that is chosen can have lost its last one.
      .filter(({ value, count }) => count > 0 || value === kind),
  ];

  const listOf = (title: string, all: readonly Item[]) =>
    isWhole ? (
      <Rows label={title}>
        {all.map((item) => (
          <Package
            key={item.own.id}
            on={item.own.id === asked}
            {...wholeOf(item)}
            onUse={(isUsed) => hold(item.own.id, title, isUsed)}
          />
        ))}
      </Rows>
    ) : (
      <Tiles label={title} items={all} isList={view === "list"} chosen={asked} {...{ first, onChoose }} />
    );

  const isLookedFor = asked !== undefined && !offer && !packages.some(({ id }) => id === asked);
  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: what is in it has the focus, and the arrows go from one to the next.
    <section ref={box} className={styles.packages} data-view={view} onKeyDown={onKeyDown}>
      <Ways title="Packages" handling={handling} />
      {unread && (
        <Note kind="alert">
          <p>{unread.say}</p>
          {unread.broken && (
            <Button
              onClick={() => act("Starting again…", () => ask("/api/package-list", { method: "POST" }))}
              disabled={busy !== ""}
            >
              Start with an empty list
            </Button>
          )}
        </Note>
      )}
      {busy && <Note kind="status">{busy}</Note>}
      {said && (
        <div ref={no}>
          <Why said={said} />
        </div>
      )}
      {offer && offer.ask !== "no" && (
        <div data-help="own-packages/from-a-file-or-a-folder">
          <PackageQuestion
            key={offer.offer}
            offer={offer}
            busy={busy !== ""}
            onYes={(remove) => install(offer, true, remove)}
            onNo={cancel}
          />
        </div>
      )}
      {packages.length > 0 && updates && <News told={updates} />}
      {packages.length === 0 && !offer && !unread && (
        <Empty icon="marketplace" title="Nothing is installed yet">
          <p>
            A package brings widgets, themes, screens or a new data source. Get one from Themely, or open a file that
            ends in .sidegrid.
          </p>
        </Empty>
      )}
      {isLookedFor && (
        <Note>
          <p>{`${asked} isn't installed. Install it from its file: everything you made with it then works again, with its settings.`}</p>
        </Note>
      )}
      {packages.length > 0 && (
        <div className={styles.tools}>
          {isMany && (
            <>
              <Text
                type="search"
                aria-label="Search installed packages"
                placeholder="Search installed packages"
                value={typed}
                onChange={({ target }) => shown.setTyped(target.value)}
              />
              <Choice
                aria-label="Sort by"
                value={sort}
                options={SORTS}
                onChange={({ target }) => shown.setSort(target.value as Sort)}
              />
            </>
          )}
          <Segments label="View" options={VIEWS} value={view} onValue={onView} />
        </div>
      )}
      {isMany && kinds.length > 2 && (
        <div>
          <Segments
            label="Type"
            options={kinds}
            value={kind ?? ALL}
            onValue={(next) => shown.setKind(next === ALL ? undefined : next)}
          />
        </div>
      )}
      {groups.map(({ title, about, items }) => (
        <Fragment key={title}>
          {(about || groups.length > 1) && (
            <div className={styles.group}>
              <h3>{title}</h3>
              {about && <p>{about}</p>}
            </div>
          )}
          {listOf(title, items)}
        </Fragment>
      ))}
      {packages.length > 0 && some.length === 0 && (
        <Empty icon="search" title="No matching packages">
          <p>Search by package contents, name or publisher.</p>
          <Button onClick={shown.setAll}>Show all</Button>
        </Empty>
      )}
    </section>
  );
}

import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { Button } from "../../ui/button.tsx";
import { Text } from "../../ui/field.tsx";
import { Icon } from "../../ui/icon.tsx";
import { Entry } from "../../ui/list.tsx";
import { Empty, Note } from "../../ui/note.tsx";
import { useAround } from "../draw/around.ts";
import { go } from "../frame/address.ts";
import { Layout } from "../frame/layout.tsx";
import { say } from "../frame/messages.tsx";
import type { SectionProps } from "../frame/sections.ts";
import { Top } from "../frame/top.tsx";
import { Waiting } from "../frame/waiting.tsx";
import { add, useAdding } from "./adding.ts";
import { DeleteQuestion } from "./delete-question.tsx";
import { remove } from "./deleted.ts";
import { FileDetails } from "./file-details.tsx";
import { type File, fileOf, useLibrary } from "./files.ts";
import { useFills } from "./fills.ts";
import { ALL, extra, type Group, inOrder, KINDS, OTHER, TIDY } from "./groups.ts";
import { Notes } from "./notes.tsx";
import styles from "./section.module.css";
import { allTags, tagsOf, useTags } from "./tags.tsx";
import { OWN, OwnDetails, OwnThings, useOwn } from "./things.tsx";
import { DropHere, Tiles } from "./tiles.tsx";
import { count, sizeOf } from "./words.ts";

const ENDINGS = ".png,.jpg,.jpeg,.webp,.svg,.mp4,.webm,.woff2";

/** Files that are dropped anywhere in the window. Whether some are held over it now. */
function useDrop(onFiles: ((files: FileList) => void) | undefined): boolean {
  const [isOver, setOver] = useState(false);
  const latest = useRef(onFiles);
  latest.current = onFiles;
  useEffect(() => {
    const hasFiles = (event: DragEvent) => event.dataTransfer?.types.includes("Files") ?? false;
    const over = (event: DragEvent) => {
      if (!hasFiles(event)) return;
      event.preventDefault();
      if (event.dataTransfer) event.dataTransfer.dropEffect = latest.current ? "copy" : "none";
      setOver(latest.current !== undefined);
    };
    // Out of the window it comes from nowhere. From one part of it to the next it doesn't.
    const out = (event: DragEvent) => event.relatedTarget === null && setOver(false);
    const drop = (event: DragEvent) => {
      if (!hasFiles(event)) return;
      event.preventDefault();
      setOver(false);
      if (event.dataTransfer) latest.current?.(event.dataTransfer.files);
    };
    window.addEventListener("dragover", over);
    window.addEventListener("dragleave", out);
    window.addEventListener("drop", drop);
    return () => {
      window.removeEventListener("dragover", over);
      window.removeEventListener("dragleave", out);
      window.removeEventListener("drop", drop);
    };
  }, []);
  return isOver;
}

/** Says what came in once all of it is there, and chooses it. */
function useAdded(onAdded: (names: string[]) => void) {
  const { left, added, had } = useAdding();
  const seen = useRef(added);
  useEffect(() => {
    if (left > 0 || added === seen.current) return;
    seen.current = added;
    if (added.length === 0) return;
    const fresh = added.length - had;
    const what = added.length === 1 ? added[0] : count(added.length, "file");
    if (fresh === 0) say(`${what} ${added.length === 1 ? "is" : "are"} here already.`);
    else say(had > 0 ? `${count(fresh, "file")} added. The others are here already.` : `${what} added.`);
    onAdded(added);
  }, [left, added, had, onAdded]);
}

/** The address says what is shown: `#library/picture`, or `#library/tag/holiday`. */
export default function Library({ rest: [asked = ALL.id, tag] }: SectionProps) {
  const { now: library, why } = useLibrary();
  const around = useAround();
  const own = useOwn(around);
  const tags = useTags().doc;
  const [search, setSearch] = useState("");
  const [chosen, setChosen] = useState<ReadonlySet<string>>(new Set());
  const [question, setQuestion] = useState<{ names: string[]; isAgain: boolean }>();
  const [isBusy, setBusy] = useState(false);
  const [failed, setFailed] = useState<string>();
  const middle = useRef<HTMLDivElement>(null);
  const pick = useRef<HTMLInputElement>(null);

  const files = library?.files ?? [];
  const names = useMemo(() => new Set(library?.files.map(({ name }) => name)), [library]);
  const things = OWN.find(({ id }) => id === asked);
  const isTag = asked === "tag" && tag !== undefined;
  const group: Group = isTag
    ? {
        ...ALL,
        id: `tag/${tag}`,
        title: tag,
        has: ({ name }) => tagsOf(tags, name).includes(tag),
        none: "No file has this tag.",
      }
    : ([...KINDS, OTHER, ...TIDY].find(({ id }) => id === asked) ?? ALL);
  const words = search.toLowerCase().split(/\s+/).filter(Boolean);
  const isFound = (...texts: string[]) =>
    words.every((word) => texts.some((text) => text.toLowerCase().includes(word)));
  const inGroup = files.filter(group.has);
  const found = inOrder(
    group.id,
    inGroup.filter(({ name }) => isFound(name, ...tagsOf(tags, name))),
  );
  const picked = found.filter(({ name }) => chosen.has(name));
  const [first] = picked;
  const same =
    picked.length === 1 && first?.same ? files.filter((one) => one.same === first.same && one !== first) : [];

  const { screen, fills } = useFills(around);
  const canAdd = library !== undefined && around !== undefined;
  const take = (list: Iterable<globalThis.File>) => void add(list, fills);
  const isOver = useDrop(canAdd ? take : undefined);

  const show = (...to: string[]) => {
    setSearch("");
    setChosen(new Set());
    go("library", ...to);
  };
  const choose = (next: string[]) => setChosen(new Set(next));
  const onAdded = useRef((added: string[]) => {
    setSearch("");
    go("library", ALL.id);
    setChosen(new Set(added));
  });
  useAdded(onAdded.current);

  /** The details take the focus when they come. Whoever chooses with the keys goes on in the list. */
  const from = useRef<Element>(null);
  const select = (next: string[]) => {
    from.current = middle.current?.contains(document.activeElement) ? document.activeElement : null;
    choose(next);
  };
  // biome-ignore lint/correctness/useExhaustiveDependencies: each time something else is chosen.
  useLayoutEffect(() => {
    const before = from.current;
    from.current = null;
    if (before instanceof HTMLElement && before.isConnected && document.activeElement !== before) before.focus();
  }, [chosen]);

  /** Where the focus goes when what had it is deleted: the first of these that is still there. */
  const next = useRef<string[]>(undefined);
  useLayoutEffect(() => {
    if (isBusy || question || !next.current) return;
    const names = next.current;
    next.current = undefined;
    // frame/focus.ts has given it to the whole middle, for want of anything nearer.
    if (!document.activeElement?.matches("body, main")) return;
    const tiles = [...(middle.current?.querySelectorAll<HTMLElement>("[data-name]") ?? [])];
    const tile = names.map((name) => tiles.find(({ dataset }) => dataset.name === name)).find(Boolean);
    const search = middle.current?.querySelector<HTMLElement>("input[type=search]");
    // Where nothing is left there is no search either: then it is what can be done there, such as to take it back.
    (tile?.querySelector("button") ?? search ?? middle.current?.querySelector("button"))?.focus();
  }, [isBusy, question]);

  const run = async (all: File[]) => {
    const order = found.map(({ name }) => name);
    const going = new Set(all.map(({ name }) => name));
    const at = order.findIndex((name) => going.has(name));
    next.current = [...order.slice(at), ...order.slice(0, at).reverse()];
    setBusy(true);
    setFailed(undefined);
    const { again, why: no } = await remove(all);
    setBusy(false);
    setFailed(no);
    // Only what is there still: another window can have deleted it.
    const left = again.filter((name) => fileOf(name));
    setQuestion(left.length > 0 ? { names: left, isAgain: true } : undefined);
  };
  const toGo = files.filter(({ name, version }) => version && question?.names.includes(name));
  const askDelete = (all = picked) => {
    const going = all.filter(({ version }) => version);
    if (going.length === 0 || isBusy) return;
    if (going.every(({ told }) => told === undefined)) void run(going);
    else setQuestion({ names: going.map(({ name }) => name), isAgain: false });
  };

  const entry = ({ id, title, icon }: Pick<Group, "id" | "title" | "icon">, number: number, ...to: string[]) => {
    const isOn = things ? things.id === id : group.id === id;
    const path = to.length > 0 ? to : [id];
    return <Entry key={id} icon={icon} title={title} count={number} on={isOn} onChoose={() => show(...path)} />;
  };
  const ofGroup = (one: Group) => entry(one, files.filter(one.has).length);
  const theTags = allTags(tags, names);
  const list = library && (
    <>
      {ofGroup(ALL)}
      {KINDS.map(ofGroup)}
      {files.some(OTHER.has) && ofGroup(OTHER)}
      <h2 className={styles.head}>Tidy up</h2>
      {TIDY.map(ofGroup)}
      <h2 className={styles.head}>Made by you</h2>
      {OWN.map((one) => entry(one, own[one.id]?.length ?? 0))}
      {theTags.length > 0 && <h2 className={styles.head}>Tags</h2>}
      {theTags.map(([title, number]) => entry({ id: `tag/${title}`, title, icon: "tag" }, number, "tag", title))}
    </>
  );

  const thing = things && own[things.id]?.find(({ name }) => chosen.has(name));
  const details = things
    ? thing && <OwnDetails group={things} own={thing} onClose={() => choose([])} />
    : picked.length > 0 && (
        <FileDetails
          files={picked}
          same={same}
          isBusy={isBusy}
          onChoose={(next) => {
            // One of the others can be in no group that is shown.
            if (next.some((name) => !found.some((file) => file.name === name))) show(ALL.id);
            choose(next);
          }}
          onDelete={() => askDelete()}
        />
      );
  const addButton = (kind?: "main") => (
    <Button kind={kind} icon="plus" disabled={!canAdd} onClick={() => pick.current?.click()}>
      Add files
    </Button>
  );
  const hint = `A picture that is larger than your largest screen needs, ${screen.width}\u00a0×\u00a0${screen.height}, is made smaller, and what a camera wrote in it goes. A very large PNG becomes a JPEG. The files you add stay where they are.`;
  const spare = group.id === "same" ? extra(found) : [];
  const ownFound = things ? (own[things.id] ?? []).filter(({ name, title }) => isFound(name, title)) : [];
  const isNone = things ? ownFound.length === 0 : found.length === 0;

  const body = () => {
    if (!library)
      return why ? (
        <Empty icon="alert" title="The library can't be read">
          <p>{why}</p>
        </Empty>
      ) : (
        <Waiting />
      );
    if (files.length === 0 && group === ALL && !things)
      return (
        <Empty icon="library" title="Nothing is here yet">
          <p>Your pictures, videos, icons and fonts, for every screen. Drop them here, or choose them.</p>
          <p>{hint}</p>
          {addButton("main")}
        </Empty>
      );
    if (isNone)
      return words.length > 0 ? (
        <Empty icon="search" title="Nothing is called that">
          <p>Names and tags are looked through.</p>
          <Button onClick={() => setSearch("")}>Show all</Button>
        </Empty>
      ) : (
        <Empty icon={(things ?? group).icon} title={things ? `No ${things.title.toLowerCase()} yet` : "Nothing here"}>
          <p>{(things ?? group).none}</p>
        </Empty>
      );
    if (things)
      return <OwnThings group={things} all={ownFound} chosen={thing?.name} onChoose={(name) => select([name])} />;
    return <Tiles label={group.title} files={found} chosen={chosen} onChoose={select} onDelete={() => askDelete()} />;
  };

  return (
    <>
      <Top
        title="Library"
        about={library && `${count(files.length, "file")}, ${sizeOf(files.reduce((n, f) => n + f.bytes, 0))}`}
      >
        {addButton()}
      </Top>
      <input
        ref={pick}
        type="file"
        multiple
        hidden
        accept={ENDINGS}
        aria-label="Files to add"
        onChange={(event) => {
          if (event.target.files) take([...event.target.files]);
          // The same one can be chosen again.
          event.target.value = "";
        }}
      />
      <Layout
        list={list}
        details={details || undefined}
        detailsOf={thing?.name ?? (picked.length === 1 ? first?.name : "several")}
      >
        <div ref={middle} className={styles.middle}>
          <Notes />
          {failed && <Note kind="alert">{failed}</Note>}
          {library && why && <Note kind="alert">{why} This is how it was before.</Note>}
          {library && (words.length > 0 || !isNone) && (
            <div className={styles.tools}>
              <span className={styles.search}>
                <Icon name="search" />
                <Text
                  type="search"
                  placeholder={`Search in ${(things ?? group).title.toLowerCase()}`}
                  aria-label="Search the library"
                  value={search}
                  onChange={(event) => setSearch(event.target.value)}
                />
              </span>
              {spare.length > 0 && (
                <Button onClick={() => choose(spare.map(({ name }) => name))}>Select all but one of each</Button>
              )}
              {!things && picked.length > 1 && <span className={styles.count}>{picked.length} selected</span>}
            </div>
          )}
          {body()}
        </div>
      </Layout>
      {isOver && <DropHere>{hint}</DropHere>}
      {toGo.length > 0 && question && library && (
        <DeleteQuestion
          files={toGo}
          unsure={library.unsure}
          isAgain={question.isAgain}
          isBusy={isBusy}
          onYes={() => void run(toGo)}
          onNo={() => setQuestion(undefined)}
        />
      )}
    </>
  );
}

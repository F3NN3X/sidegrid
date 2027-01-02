import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Button } from "../../ui/button.tsx";
import { Empty } from "../../ui/note.tsx";
import { type Around, useAround } from "../draw/around.ts";
import { overlapsOf } from "../draw/cards.ts";
import { type AsDisplay, useDrawn } from "../draw/drawn.ts";
import { keepOpen, lastOpen, type OwnScreen, ownOf } from "../draw/own.ts";
import { useFile } from "../files/use.ts";
import { go, replace } from "../frame/address.ts";
import { isKey } from "../frame/keys/list.ts";
import { TEXTS, useKeys } from "../frame/keys.ts";
import { Layout } from "../frame/layout.tsx";
import { say } from "../frame/messages.tsx";
import type { SectionProps } from "../frame/sections.ts";
import { learned } from "../frame/tip.tsx";
import { Top } from "../frame/top.tsx";
import { leave } from "../frame/unsaved.tsx";
import { Waiting } from "../frame/waiting.tsx";
import { useComing } from "./add/come.ts";
import { detailsOf } from "./card/card.tsx";
import { Desk } from "./desk/desk.tsx";
import type { Editing } from "./editing.ts";
import { Line } from "./line/line.tsx";
import { doneOn } from "./pages/changes.ts";
import { Pages } from "./pages/pages.tsx";
import { comesBack, layerCards } from "./pinned/items.ts";
import { focusCard } from "./place/drag.ts";
import { useLongPress } from "./several/long-press.ts";
import { useLooked } from "./try/looked.ts";
import { Preview } from "./try/preview.tsx";

/** As a display that nothing was set for draws it. */
const USUAL: AsDisplay = {};

const toScreens = <Button onClick={() => go("screens")}>Go to Screens</Button>;

/** What the address says after the page when it is about what is pinned. */
const PINNED = "pinned";

/**
 * The address names the screen and the page: `#edit/desk/main`, and `#edit/desk/main/pinned` what is pinned, over that page. Without a
 * screen it is the one that was open last.
 */
export default function Edit({ rest: [id, page, part] }: SectionProps) {
  const around = useAround();
  const screens = useMemo(() => around && ownOf(around), [around]);
  useEffect(() => {
    const last = id ? undefined : screens && lastOpen(screens);
    if (last) replace("edit", ...last);
  }, [id, screens]);
  if (around && screens && id) {
    const isLayer = part === PINNED;
    return <Opened key={id} {...{ id, page, isLayer, around, screens }} />;
  }
  return (
    <>
      <Top title="Edit" />
      <Layout>
        {screens?.length === 0 ? (
          <Empty icon="edit" title="No screens yet">
            <p>Create a screen in Screens, then add widgets to its pages.</p>
            {toScreens}
          </Empty>
        ) : (
          <Waiting />
        )}
      </Layout>
    </>
  );
}

interface Props {
  id: string;
  /** What the address says. It can be one that isn't there any more. */
  page: string | undefined;
  isLayer: boolean;
  around: Around;
  screens: OwnScreen[];
}

function Opened({ id, page: asked, isLayer, around, screens }: Props) {
  const { file, ...state } = useFile("screens", id, undefined, overlapsOf);
  file.comesBack = comesBack;
  const { doc: screen, is, why, said, findings, checked } = state;
  const drawn = useDrawn(screen, USUAL);
  useLongPress();
  const looked = useLooked();
  /** What lies over the canvas at the top: the screen has its room under it. */
  const [above, setAbove] = useState<HTMLElement | null>(null);
  const [cards, setCards] = useState<readonly string[]>([]);
  const [part, setPart] = useState<string>();
  /** The page that was shown last: it stays when the address names none, wherever it is moved to. */
  const last = useRef<string>(undefined);
  /** The panel of the page goes for a card on it, with what is half made there. Going to another page asks by itself. */
  const pick = useCallback(
    (next: readonly string[]) => {
      const { doc } = file.state();
      const on = isLayer ? doc?.pinned : doc?.pages.find(({ id }) => id === last.current)?.cards;
      const change = () => {
        setCards(next);
        setPart(undefined);
      };
      if (on?.some(({ id }) => next.includes(id))) leave(change);
      else change();
    },
    [file, isLayer],
  );
  useEffect(() => {
    if (cards.length > 0) learned("choose");
  }, [cards]);
  const choose = useCallback((card: string | undefined) => pick(card === undefined ? [] : [card]), [pick]);
  const byId = (page?: string) => screen?.pages.find((one) => one.id === page);
  const page = byId(asked) ?? byId(last.current) ?? screen?.pages[0];
  const shown = page?.id;
  last.current = shown;
  const show = useCallback((next: string) => go("edit", id, next, ...(isLayer ? [PINNED] : [])), [id, isLayer]);
  /** What the keys go on with once it is on the canvas. */
  const next = useRef<string>(undefined);
  /** Its cards are there to be found once the canvas has been measured. */
  const [isDrawn, setDrawn] = useState(false);
  const toLayer = useCallback(
    (isLayer: boolean, ids: readonly string[] = []) => {
      setCards(ids);
      setPart(undefined);
      next.current = ids[0];
      go("edit", id, last.current ?? "", ...(isLayer ? [PINNED] : []));
    },
    [id],
  );
  const toPart = useCallback(
    (item: string, part?: string) => {
      const open = () => {
        setCards([item]);
        setPart(part);
      };
      if (isLayer) return leave(open);
      // The address asks by itself.
      toLayer(true, [item]);
      open();
    },
    [isLayer, toLayer],
  );
  useEffect(() => {
    if (shown) keepOpen(id, shown);
  }, [id, shown]);
  /** What was said before Edit was opened is no news. */
  const heard = useRef(said);
  useEffect(() => {
    if (said === heard.current) return;
    heard.current = said;
    // Of the old work the top line asks.
    if (said && said.about !== "old") say(said.text);
  }, [said]);
  const turn = (to: "undo" | "redo") => {
    const before = file.state().doc;
    file[to]();
    const after = file.state().doc;
    const on = before && after && page && doneOn(before, after, page.id);
    if (on) show(on);
  };
  useKeys((event) => {
    const done = isKey(event, "redo") ? "redo" : isKey(event, "undo") ? "undo" : undefined;
    if (!done) return;
    event.preventDefault();
    turn(done);
  }, TEXTS);
  const edit = useMemo((): Editing | undefined => {
    if (!screen || !page || !drawn) return undefined;
    const all = isLayer ? layerCards(screen) : page.cards;
    const picked = all.filter((one) => cards.includes(one.id));
    const chosen = picked.length === 1 ? picked[0] : undefined;
    const about = { drawn, around, findings, checked: checked ?? screen };
    const ways = { choose, pick, show, toLayer, part, toPart };
    return { id, file, is, screen, page, isLayer, cards: all, chosen, picked, ...ways, ...about };
  }, [
    id,
    file,
    is,
    screen,
    page,
    isLayer,
    cards,
    choose,
    pick,
    show,
    toLayer,
    part,
    toPart,
    drawn,
    around,
    findings,
    checked,
  ]);

  useEffect(() => {
    if (!isDrawn || !edit?.cards.some((one) => one.id === next.current)) return;
    if (next.current) focusCard(next.current);
    next.current = undefined;
  }, [edit, isDrawn]);

  useComing(id, edit, isDrawn);

  if (!edit) return <NotThere is={is} why={why} />;
  const onGo = (to: string, on?: string) => {
    go("edit", id, to);
    choose(on);
  };
  return (
    <>
      <Line
        {...{ id, state, file, screens, onGo }}
        onTurn={turn}
        screen={edit.screen}
        page={edit.page.id}
        onPreview={() => looked.onPreview(true)}
      />
      <Layout
        isCanvas
        details={detailsOf(edit)}
        detailsOf={
          edit.chosen
            ? `card ${edit.chosen.id} ${part ?? ""}`
            : `${edit.picked.length > 0 ? "several" : isLayer ? "pinned" : "page"} ${edit.page.id}`
        }
      >
        <Desk edit={edit} looked={looked} above={above} onDrawn={setDrawn} />
        <Pages edit={edit} onHead={setAbove} />
      </Layout>
      {looked.isPreview && (
        <Preview
          edit={edit}
          size={looked.shape}
          trying={looked.trying}
          onTrying={looked.onTrying}
          onClose={() => looked.onPreview(false)}
        />
      )}
    </>
  );
}

function NotThere({ is, why }: { is: ReturnType<typeof useFile<"screens">>["is"]; why?: string }) {
  const words: Partial<Record<typeof is, [string, string]>> = {
    missing: ["Screen unavailable", "It may have been renamed or deleted. Check Screens."],
    broken: ["This screen can't be opened", why ?? "Can't read the screen file. Check the file or restore a backup."],
  };
  const [title, about] = words[is] ?? [];
  return (
    <>
      <Top title="Edit" />
      <Layout>
        {title ? (
          <Empty icon="alert" title={title}>
            <p>{about}</p>
            {toScreens}
          </Empty>
        ) : (
          <Waiting />
        )}
      </Layout>
    </>
  );
}

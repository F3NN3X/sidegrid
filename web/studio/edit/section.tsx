import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Button } from "../../ui/button.tsx";
import { Empty } from "../../ui/note.tsx";
import { type Around, useAround } from "../draw/around.ts";
import { type AsDisplay, useDrawn } from "../draw/drawn.ts";
import { useFile } from "../files/use.ts";
import { go, replace } from "../frame/address.ts";
import { keep, kept } from "../frame/kept.ts";
import { Layout } from "../frame/layout.tsx";
import { say } from "../frame/messages.tsx";
import type { SectionProps } from "../frame/sections.ts";
import { Top } from "../frame/top.tsx";
import { Waiting } from "../frame/waiting.tsx";
import { detailsOf } from "./card/card.tsx";
import { overlapsOf } from "./desk/cards.ts";
import { Desk } from "./desk/desk.tsx";
import { TEXTS, useKeys } from "./desk/keys.ts";
import type { Editing } from "./editing.ts";
import { Line } from "./line/line.tsx";
import { doneOn } from "./pages/changes.ts";
import { Pages } from "./pages/pages.tsx";

/** What the screen that was open last is kept under. */
const LAST = "edit";
const MINE = "mine/";
/** As a display that nothing was set for draws it. */
const USUAL: AsDisplay = {};

const toScreens = <Button onClick={() => go("screens")}>Go to Screens</Button>;

/** The user's own screens. Those of packages and of Sidegrid can't be changed. */
function ownOf({ screens }: Around): { id: string; title: string }[] {
  const own = [...screens.values()].filter(({ name }) => name.startsWith(MINE));
  return own.map(({ name, doc }) => ({ id: name.slice(MINE.length), title: doc?.title ?? name }));
}

/** The address names the screen and the page: `#edit/desk/main`. Without a screen it is the one that was open last. */
export default function Edit({ rest: [id, page] }: SectionProps) {
  const around = useAround();
  const screens = useMemo(() => around && ownOf(around), [around]);
  const first = screens?.find((one) => one.id === kept(LAST))?.id ?? screens?.[0]?.id;
  useEffect(() => {
    if (!id && first) replace("edit", first);
  }, [id, first]);
  if (around && screens && id) return <Opened key={id} id={id} page={page} around={around} screens={screens} />;
  return (
    <>
      <Top title="Edit" />
      <Layout>
        {screens?.length === 0 ? (
          <Empty icon="edit" title="You have no screen yet">
            <p>A screen has the pages that a display shows. Make one under Screens, and change it here.</p>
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
  around: Around;
  screens: { id: string; title: string }[];
}

function Opened({ id, page: asked, around, screens }: Props) {
  const { file, ...state } = useFile("screens", id, undefined, overlapsOf);
  const { doc: screen, is, why, said, findings, checked } = state;
  const drawn = useDrawn(screen, USUAL);
  const [card, choose] = useState<string>();
  /** The page that was shown last: it stays when the address names none, wherever it is moved to. */
  const last = useRef<string>(undefined);
  const byId = (page?: string) => screen?.pages.find((one) => one.id === page);
  const page = byId(asked) ?? byId(last.current) ?? screen?.pages[0];
  last.current = page?.id;
  const show = useCallback((next: string) => go("edit", id, next), [id]);
  const isThere = screen !== undefined;
  useEffect(() => {
    if (isThere) keep(LAST, id);
  }, [isThere, id]);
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
    if (!event.ctrlKey || event.altKey) return;
    const key = event.key.toLowerCase();
    const done = key === "y" || (key === "z" && event.shiftKey) ? "redo" : key === "z" ? "undo" : undefined;
    if (!done) return;
    event.preventDefault();
    turn(done);
  }, TEXTS);
  const edit = useMemo((): Editing | undefined => {
    if (!screen || !page || !drawn) return undefined;
    const chosen = page.cards.find((one) => one.id === card && !one.off);
    return { id, file, screen, page, chosen, choose, show, drawn, around, findings, checked: checked ?? screen };
  }, [id, file, screen, page, card, show, drawn, around, findings, checked]);

  if (!edit) return <NotThere is={is} why={why} />;
  const onGo = (to: string, on?: string) => {
    show(to);
    choose(on);
  };
  return (
    <>
      <Line {...{ id, state, file, screens, onGo }} onTurn={turn} screen={edit.screen} page={edit.page.id} />
      <Layout
        isCanvas
        details={detailsOf(edit)}
        detailsOf={edit.chosen ? `card ${edit.chosen.id}` : `page ${edit.page.id}`}
      >
        <Desk edit={edit} />
        <Pages edit={edit} />
      </Layout>
    </>
  );
}

function NotThere({ is, why }: { is: ReturnType<typeof useFile<"screens">>["is"]; why?: string }) {
  const words: Partial<Record<typeof is, [string, string]>> = {
    missing: ["This screen isn't there any more", "It was deleted, or it has another name now."],
    broken: ["This screen can't be opened", why ?? "Its file can't be read."],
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

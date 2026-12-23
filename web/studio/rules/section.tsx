import { useEffect, useMemo, useRef } from "react";
import type { Screen } from "../../formats/types.ts";
import { Button } from "../../ui/button.tsx";
import { Entry } from "../../ui/list.tsx";
import type { MenuItem } from "../../ui/menu.tsx";
import { Empty, Note } from "../../ui/note.tsx";
import { useAround } from "../draw/around.ts";
import { type AsDisplay, useDrawn } from "../draw/drawn.ts";
import { lastOpen, type OwnScreen, ownOf } from "../draw/own.ts";
import { Saved } from "../draw/saved.tsx";
import { At, Old } from "../draw/where.tsx";
import type { Doc, State } from "../files/document.ts";
import { troubleOf } from "../files/trouble.ts";
import { useFile } from "../files/use.ts";
import { go, replace } from "../frame/address.ts";
import { isKey, keysOf } from "../frame/keys/list.ts";
import { TEXTS, useKeys } from "../frame/keys.ts";
import { Layout } from "../frame/layout.tsx";
import { say } from "../frame/messages.tsx";
import { useOffers } from "../frame/search/offers.ts";
import type { SectionProps } from "../frame/sections.ts";
import { InTop, Top } from "../frame/top.tsx";
import { Waiting } from "../frame/waiting.tsx";
import { Rules } from "../pick/rules/rules.tsx";
import styles from "./section.module.css";

/** As a display that nothing was set for draws it. */
const USUAL: AsDisplay = {};

/** Which page is shown by itself, and when. The address names the screen, and the page when only its rules are asked for: `#rules/desk/main`. */
export default function RulesSection({ rest: [id, page] }: SectionProps) {
  const around = useAround();
  const screens = useMemo(() => around && ownOf(around), [around]);
  useEffect(() => {
    const last = id ? undefined : screens && lastOpen(screens);
    if (last) replace("rules", last[0]);
  }, [id, screens]);
  if (screens && id) return <Opened key={id} id={id} asked={page} screens={screens} />;
  if (screens?.length !== 0) return <Instead />;
  return (
    <Instead title="You have no screen yet">
      <p>A rule shows a page of a screen when something is so. Make a screen first.</p>
      <Button onClick={() => go("screens")}>Go to Screens</Button>
    </Instead>
  );
}

/** Instead of the rules, with a title. Without one they are on their way. */
function Instead({ title, children }: { title?: string; children?: React.ReactNode }) {
  return (
    <>
      <Top title="Rules" />
      <Layout>
        {title ? (
          <Empty icon="rules" title={title}>
            {children}
          </Empty>
        ) : (
          <Waiting />
        )}
      </Layout>
    </>
  );
}

function Opened({ id, asked, screens }: { id: string; asked: string | undefined; screens: OwnScreen[] }) {
  const { file, ...state } = useFile("screens", id);
  const { doc: screen, is, why, said } = state;
  const drawn = useDrawn(screen, USUAL);
  /** What was said before this was opened is no news. */
  const heard = useRef(said);
  useEffect(() => {
    if (said === heard.current) return;
    heard.current = said;
    // Of the old work the top line asks.
    if (said && said.about !== "old") say(said.text);
  }, [said]);
  useKeys((event) => {
    const done = isKey(event, "redo") ? "redo" : isKey(event, "undo") ? "undo" : undefined;
    if (!done) return;
    event.preventDefault();
    file[done]();
  }, TEXTS);
  if (is === "missing") return <Instead title="This screen isn't there any more" />;
  if (is === "broken") return <Instead title="This screen can't be opened">{why && <p>{why}</p>}</Instead>;
  if (!screen || !drawn) return <Instead />;
  const page = screen.pages.find((one) => one.id === asked);
  const { rules = [] } = screen;
  const count = (of: string) => rules.filter((rule) => rule.page === of).length;
  const trouble = troubleOf(state);
  return (
    <>
      <Line {...{ id, state, file, screen, screens }} page={page?.id} />
      <Layout
        list={
          <>
            <Entry
              icon="rules"
              title="All rules"
              count={rules.length}
              on={page === undefined}
              onChoose={() => go("rules", id)}
            />
            <h2 className={styles.pages}>Pages</h2>
            {screen.pages.map((one) => (
              <Entry
                key={one.id}
                title={one.title}
                count={count(one.id) || undefined}
                on={one === page}
                onChoose={() => go("rules", id, one.id)}
              />
            ))}
          </>
        }
      >
        <div className={styles.middle}>
          <header className={styles.head}>
            <h2>{page ? page.title : "All rules"}</h2>
            <p>
              {page
                ? "What shows this page by itself. The numbers are the places in the list of the whole screen."
                : "They are read from the top, and the first one that is true shows its page."}
            </p>
          </header>
          {trouble && <Note kind="alert">{trouble}</Note>}
          <Rules key={page?.id ?? ""} {...{ id, file, screen, is, drawn }} only={page?.id} />
          <p className={styles.last}>
            {page && count(page.id) === 0
              ? "No rule shows this page yet. It is there when somebody goes to it."
              : "When none is true any more, a display goes back to the page it was on. After a touch the rules wait, 5 minutes if you set nothing else for the display."}
          </p>
        </div>
      </Layout>
    </>
  );
}

interface LineProps {
  id: string;
  state: State<Screen>;
  file: Doc<Screen>;
  screen: Screen;
  page: string | undefined;
  screens: OwnScreen[];
}

/** Which screen it is about, whether it is saved, and the way back. */
function Line({ id, state, file, screen, page, screens }: LineProps) {
  const items: MenuItem[] = [
    ...screens.map((one) => ({
      id: `screen ${one.id}`,
      title: one.id === id ? screen.title : one.title,
      on: one.id === id,
      onChoose: () => go("rules", one.id),
    })),
    "line",
    ...screen.pages.map((one) => ({
      id: `page ${one.id}`,
      title: one.title,
      on: one.id === page,
      onChoose: () => go("rules", id, one.id),
    })),
  ];
  useOffers([
    ...(state.canUndo ? [{ title: "Undo", run: () => file.undo() }] : []),
    ...(state.canRedo ? [{ title: "Redo", run: () => file.redo() }] : []),
  ]);
  return (
    <InTop>
      <At title={screen.title} about="Rules of this screen" items={items} />
      <span className={styles.space} />
      {state.hasOld && <Old onTake={() => file.takeOld()} onDrop={() => file.dropOld()} what="screen" />}
      <Saved
        state={state}
        screen={state.checked ?? screen}
        name={`mine/${id}`}
        onGo={(to, card) => go("edit", id, to, ...(card ? [card] : []))}
      />
      <Button
        kind="bare"
        icon="undo"
        tip={`Undo (${keysOf("undo")})`}
        disabled={!state.canUndo}
        onClick={() => file.undo()}
      />
      <Button
        kind="bare"
        icon="redo"
        tip={`Redo (${keysOf("redo")})`}
        disabled={!state.canRedo}
        onClick={() => file.redo()}
      />
    </InTop>
  );
}

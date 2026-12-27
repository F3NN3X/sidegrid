import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { flushSync } from "react-dom";
import { Button } from "../../ui/button.tsx";
import { Choice } from "../../ui/choice.tsx";
import { Entry } from "../../ui/list.tsx";
import { Empty, Note } from "../../ui/note.tsx";
import { Segments } from "../../ui/segments.tsx";
import { type Around, useAround, withScreensNow } from "../draw/around.ts";
import { wornOn } from "../draw/one.ts";
import { lastOpen, ownOf } from "../draw/own.ts";
import { asUse, placesOfWidget, unsureOf } from "../draw/used.ts";
import { isEditor } from "../editor.ts";
import { forget, remove, takeBack, useDeleted } from "../files/deleted.ts";
import { idOf } from "../files/own.ts";
import { MINE } from "../files/whole.ts";
import { go, replace } from "../frame/address.ts";
import { DeletedNotes } from "../frame/deleted-notes.tsx";
import { ExportDialog } from "../frame/export/file-menu.tsx";
import { Layout } from "../frame/layout.tsx";
import { say } from "../frame/messages.tsx";
import type { SectionProps } from "../frame/sections.ts";
import { Top } from "../frame/top.tsx";
import { Waiting } from "../frame/waiting.tsx";
import { DeleteQuestion } from "../pick/delete/question.tsx";
import { brokenOf, type Origin, OWN, originOf, type Shown, widgetsOf } from "../pick/widget/kinds.ts";
import { Shelf } from "../pick/widget/shelf.tsx";
import type { Thing } from "../pick/widget/thing.ts";
import { BrokenOwn, WidgetDetails } from "./details.tsx";
import { PutQuestion } from "./put.tsx";
import { CopyQuestion } from "./questions.tsx";
import styles from "./widgets.module.css";

/** Every widget there is, drawn with the user's values. The address says which kind of them: `#widgets/Games`. */
export default function Widgets({ rest: [kind, one] }: SectionProps) {
  const around = useAround();
  return around ? (
    <All
      around={around}
      asked={kind}
      brought={kind === "open" ? one : undefined}
      gone={kind === "delete" ? one : undefined}
    />
  ) : (
    <>
      <Top title="Widgets" />
      <Layout>
        <Waiting />
      </Layout>
    </>
  );
}

type From = Origin | "all";
const PLAIN = { theme: "sidegrid/classic" };
/** Why the widgets of a package can't be used, where it isn't that the package is missing. */
const LACKS: Partial<Record<Around["lacks"][string], string>> = {
  changed: "Its files aren't what you said yes to when it was installed.",
  pulled: "Themely took this version back.",
  unvouched: "Themely doesn't vouch for it any more.",
};

/** What is asked: about a new one of the user's own, or about one that goes. `seen`: what there was when that was asked. */
type Question =
  | { is: "copy"; name: string; title: string }
  | { is: "delete"; name: string; title: string; seen: Around }
  | { is: "export"; name: string }
  | { is: "put"; thing: Thing };

interface AllProps {
  around: Around;
  asked: string | undefined;
  /** One that is to be looked at closely, asked for from somewhere else. */
  brought: string | undefined;
  /** One of the user's own that is to be deleted, asked for from there too. */
  gone: string | undefined;
}

function All({ around, asked: address, brought, gone }: AllProps) {
  const widgets = useMemo(() => widgetsOf(around), [around]);
  const broken = useMemo(() => brokenOf(around), [around]);
  const [from, setFrom] = useState<From>("all");
  const [typed, setTyped] = useState("");
  const [chosen, choose] = useState<string | null>(null);
  const [question, ask] = useState<Question>();
  const [failed, setFailed] = useState<string>();
  useEffect(() => {
    if (brought === undefined) return;
    setTyped("");
    setFrom("all");
    choose(brought);
    replace("widgets");
  }, [brought]);
  const deleted = useDeleted("widgets");
  const middle = useRef<HTMLDivElement>(null);

  // One whose file can't be read can't be drawn on, and Edit doesn't open it either.
  const screens = useMemo(
    () => ownOf(around).filter(({ id }) => around.screens.get(MINE + id)?.doc !== undefined),
    [around],
  );
  const [wearer, setWearer] = useState(() => lastOpen(screens)?.[0]);
  const on = screens.some(({ id }) => id === wearer) ? wearer : screens[0]?.id;
  const screen = on === undefined ? undefined : around.screens.get(MINE + on)?.doc;
  // biome-ignore lint/correctness/useExhaustiveDependencies: only what the cards wear of it, so nothing is drawn again for a card.
  const worn = useMemo(() => (screen ? wornOn({ screen }) : PLAIN), [screen?.theme, screen?.cards, screen?.font]);
  const drawnFor = MINE + (on ?? "none");

  const kinds = useMemo(() => [...new Set(widgets.map((one) => one.kind))], [widgets]);
  const kind = address !== undefined && kinds.includes(address) ? address : undefined;
  const isFrom = useCallback((name: string) => from === "all" || originOf(name) === from, [from]);
  const only = useCallback(
    (one: Shown) => isFrom(one.name) && (kind === undefined || one.kind === kind),
    [isFrom, kind],
  );
  const listed = widgets.filter(({ name }) => isFrom(name));

  const isThere = chosen !== null && widgets.some(({ name }) => name === chosen);
  // One that was just made can be far down.
  useEffect(() => {
    if (!isThere) return;
    const tile = document.querySelector(`main [data-widget="${CSS.escape(chosen)}"]`);
    tile?.scrollIntoView({ block: "nearest" });
  }, [chosen, isThere]);

  const own = widgets.find(({ name }) => name === chosen);
  const doc = own && around.widgets.get(own.name)?.doc;
  const copied = (name: string, title: string) => {
    ask(undefined);
    say(`${title} is yours now.`);
    // Wherever the user was, that is where it is seen.
    setTyped("");
    setFrom("all");
    choose(name);
    if (kind !== undefined) go("widgets");
  };
  const deleteIt = async (name: string, title: string, seen: Around) => {
    ask(undefined);
    setFailed(undefined);
    const why = await remove("widgets", name, title, seen);
    // The details give the focus back to the tile, which can be far down. Only after that is what was said brought into view.
    flushSync(() => {
      setFailed(why);
      if (!why) choose((now) => (now === name ? null : now));
    });
    middle.current?.closest("main")?.scrollTo(0, 0);
  };
  /** `isSure`: it is asked also when nothing has it. */
  const askDelete = async (name: string, title: string, isSure = false) => {
    const seen = await withScreensNow(around);
    if (!seen) {
      setFailed(`${title} isn't deleted. The server doesn't answer.`);
      return middle.current?.closest("main")?.scrollTo(0, 0);
    }
    const isUsed = placesOfWidget(seen, name).length > 0 || unsureOf(seen).length > 0;
    if (isUsed || isSure) ask((open) => open ?? { is: "delete", name, title, seen });
    else void deleteIt(name, title, seen);
  };
  const deleteAsked = useRef(askDelete);
  deleteAsked.current = askDelete;
  useEffect(() => {
    if (gone === undefined) return;
    replace("widgets");
    void deleteAsked.current(gone, around.widgets.get(gone)?.doc?.title ?? idOf(gone), true);
  }, [gone, around]);
  const bringBack = async (one: Parameters<typeof takeBack>[0]) => {
    const back = await takeBack(one);
    if ("why" in back) return setFailed(back.why);
    setFailed(undefined);
    if (back.isBeside) say(`${one.title} is back beside another of that name. Cards that had it show the other one.`);
    else say(`${one.title} is back.`);
  };

  const brokenOwn = broken.filter((name) => originOf(name) === "mine");
  const lacks = Object.entries(around.lacks);
  const showsBroken = typed.trim() === "" && (kind === undefined || kind === OWN);
  const has = (origin: Origin) => widgets.some(({ name }) => originOf(name) === origin);
  const entry = (title: string, count: number, to?: string) => (
    <Entry
      key={title}
      icon={to === undefined ? "widgets" : undefined}
      title={title}
      count={count}
      on={kind === to}
      onChoose={() => {
        setTyped("");
        if (to === undefined) go("widgets");
        else go("widgets", to);
      }}
    />
  );
  return (
    <>
      <Top title="Widgets" about={`${widgets.length} widgets`}>
        <Button kind="main" icon="plus" onClick={() => go("builder", "new")}>
          New widget
        </Button>
      </Top>
      <Layout
        list={
          <>
            {entry("All widgets", listed.length)}
            <h2 className={styles.head}>Kinds</h2>
            {kinds.map((title) => entry(title, listed.filter((one) => one.kind === title).length, title))}
          </>
        }
        details={
          own &&
          doc && (
            <WidgetDetails
              key={own.name}
              {...{ widget: own, doc, around, worn }}
              name={drawnFor}
              onPut={(thing) => ask({ is: "put", thing })}
              onCopy={() => ask({ is: "copy", name: own.name, title: own.title })}
              onExport={() => ask({ is: "export", name: own.name })}
              onDelete={() => void askDelete(own.name, own.title)}
              onClose={() => choose(null)}
            />
          )
        }
        detailsOf={own?.name}
      >
        <div ref={middle} className={styles.middle}>
          {(failed || deleted.length > 0) && (
            <div className={styles.notes}>
              {failed && <Note kind="alert">{failed}</Note>}
              <DeletedNotes all={deleted} onBack={(one) => void bringBack(one)} onClose={forget} />
            </div>
          )}
          {showsBroken && (from === "all" || from === "mine") && brokenOwn.length > 0 && (
            <Note kind="alert">
              <b>These of yours can't be used now:</b>
              <ul className={styles.broken}>
                {brokenOwn.map((name) => (
                  <BrokenOwn key={name} {...{ name, around }} onDelete={() => void askDelete(name, idOf(name))} />
                ))}
              </ul>
            </Note>
          )}
          {showsBroken && kind === undefined && (from === "all" || from === "package") && lacks.length > 0 && (
            <Note kind="alert">
              <b>The widgets of these packages can't be used now:</b>
              <ul className={styles.broken}>
                {lacks.map(([id, lack]) => (
                  <li key={id}>
                    <span>
                      <b>{around.packages[id] ?? id}</b>
                      <small>{LACKS[lack] ?? "Its files aren't here, or it was never installed."}</small>
                    </span>
                  </li>
                ))}
              </ul>
              {!isEditor && <Button onClick={() => go("marketplace", "installed")}>Go to Marketplace</Button>}
            </Note>
          )}
          <Shelf
            isWhole
            {...{ around, worn, widgets, only, chosen }}
            name={drawnFor}
            asked={typed}
            onAsk={setTyped}
            onChoose={({ name }) => choose(name)}
            tools={
              <>
                <Segments
                  label="Whose widgets"
                  options={[
                    { value: "all", title: "All" },
                    { value: "sidegrid", title: "Sidegrid's" },
                    { value: "package", title: "Packages'", off: !has("package") && lacks.length === 0 },
                    { value: "mine", title: "Yours", off: !has("mine") && brokenOwn.length === 0 },
                  ]}
                  value={from}
                  onValue={setFrom}
                />
                {screens.length > 0 && (
                  <div className={styles.wears}>
                    <small>In the theme of</small>
                    <Choice
                      aria-label="In the theme of"
                      value={on}
                      options={screens.map(({ id, title }) => ({ value: id, title }))}
                      onChange={({ target }) => setWearer(target.value)}
                    />
                  </div>
                )}
              </>
            }
            none={
              <Empty icon="search" title={typed.trim() ? "No widget is about that" : "None of these is here"}>
                <Button
                  onClick={() => {
                    setTyped("");
                    setFrom("all");
                    if (kind !== undefined) go("widgets");
                  }}
                >
                  Show all
                </Button>
              </Empty>
            }
          />
        </div>
      </Layout>
      {question?.is === "put" && (
        <PutQuestion {...{ around, screens }} thing={question.thing} first={on} onClose={() => ask(undefined)} />
      )}
      {question?.is === "copy" && (
        <CopyQuestion {...question} around={around} onMade={copied} onClose={() => ask(undefined)} />
      )}
      {question?.is === "export" && (
        <ExportDialog what={{ kind: "widget", name: question.name }} onClose={() => ask(undefined)} />
      )}
      {question?.is === "delete" && (
        <DeleteQuestion
          title={question.title}
          around={question.seen}
          uses={placesOfWidget(question.seen, question.name).map(asUse)}
          say="These have it. Its cards stay there and show nothing until it is back."
          onYes={() => void deleteIt(question.name, question.title, question.seen)}
          onNo={() => ask(undefined)}
        />
      )}
    </>
  );
}

import { articles, themes, widgets } from "virtual:help";
import { type ReactNode, useCallback, useDeferredValue, useLayoutEffect, useMemo, useRef } from "react";
import { Button } from "../../ui/button.tsx";
import { Text } from "../../ui/field.tsx";
import { Entry } from "../../ui/list.tsx";
import { Empty } from "../../ui/note.tsx";
import { ArticlePage } from "./article.tsx";
import { useCleared } from "./open.ts";
import { partsOf, search } from "./search.ts";
import { goBy, readTo, show, type, useSteps } from "./steps.ts";
import styles from "./view.module.css";

/** Where those are that aren't Sidegrid's. */
const ELSEWHERE = "widgets/widgets-from-elsewhere";
const byId = new Map(articles.map((article) => [article.id, article]));
const titleOf = (id: string) => byId.get(id)?.title ?? id;

/** The article and the heading of an address, also of a widget's. */
function placeOf(to: string) {
  const widget = /^widget:(.+)$/.exec(to)?.[1];
  const [id = "", heading] = (widget === undefined ? to : (widgets[widget] ?? ELSEWHERE)).split("/");
  return { article: byId.get(id), heading };
}

/** What Help shows, in the panel and in its own window: what leads through it, and under that an article, the list or what was found. */
export default function View({ tools }: { tools: ReactNode }) {
  const { to, typed, top, turn, canBack, canForward } = useSteps();
  const { article, heading } = useMemo(() => placeOf(to), [to]);
  const page = useRef<HTMLElement>(null);
  const asked = useDeferredValue(typed.trim());
  const start = useRef({ top, heading });
  start.current = { top, heading };
  useCleared(useCallback(() => type(""), []));
  // Gone to, it begins where it was left, or at its heading.
  // biome-ignore lint/correctness/useExhaustiveDependencies: each turn is one, also to the same place.
  useLayoutEffect(() => {
    const own = page.current;
    if (!own) return;
    const { top, heading } = start.current;
    const at = heading && top === 0 ? own.querySelector<HTMLElement>(`#help-${CSS.escape(heading)}`) : null;
    (at ?? own).focus({ preventScroll: true });
    if (at) at.scrollIntoView();
    else own.scrollTo(0, top);
  }, [turn]);
  return (
    <div className={styles.view}>
      <div className={styles.bar}>
        <Button kind="bare" icon="left" tip="Back" disabled={!canBack} onClick={() => goBy(-1)} />
        <Button kind="bare" icon="right" tip="Forward" disabled={!canForward} onClick={() => goBy(1)} />
        <Button kind="bare" icon="list" tip="All articles" disabled={to === "" && !typed} onClick={() => show("")} />
        <search>
          <Text
            type="search"
            aria-label="Search in Help"
            placeholder="Search in Help"
            value={typed}
            onChange={({ target }) => {
              type(target.value);
              page.current?.scrollTo(0, 0);
            }}
            onKeyDown={(event) => {
              if (event.key === "Enter") page.current?.querySelector<HTMLElement>("[data-hit]")?.click();
            }}
          />
        </search>
        {tools}
      </div>
      <section
        ref={page}
        className={styles.page}
        aria-label={asked ? "What was found" : (article?.title ?? "All articles")}
        tabIndex={-1}
        onScroll={({ currentTarget }) => readTo(currentTarget.scrollTop)}
      >
        <div className={styles.inner}>
          {asked ? <Found asked={asked} /> : article ? <ArticlePage key={to} article={article} /> : <All />}
        </div>
      </section>
    </div>
  );
}

function All() {
  return (
    <nav className={styles.all} aria-label="Articles">
      {themes.map(({ title, articles }) => (
        <section key={title} aria-label={title}>
          <h2>{title}</h2>
          {articles.map((id) => (
            <Entry key={id} title={titleOf(id)} on={false} onChoose={() => show(id)} />
          ))}
        </section>
      ))}
    </nav>
  );
}

function Found({ asked }: { asked: string }) {
  const parts = useMemo(() => partsOf(articles), []);
  const hits = useMemo(() => search(parts, asked), [parts, asked]);
  if (hits.length === 0)
    return (
      <Empty icon="search" title={`Nothing in Help is about “${asked}”`}>
        <p>Try one word of it, or look through the list of all articles.</p>
      </Empty>
    );
  return (
    <>
      <p className={styles.count} role="status">
        {hits.length === 1 ? "1 place" : `${hits.length} places`}
      </p>
      <ul className={styles.found}>
        {hits.map(({ to, title, heading, around: [before, word, after] }) => (
          <li key={to}>
            <button type="button" data-hit onClick={() => show(to)}>
              <b>{heading || title}</b>
              {heading && <small>{title}</small>}
              <span>
                {before}
                <mark>{word}</mark>
                {after}
              </span>
            </button>
          </li>
        ))}
      </ul>
    </>
  );
}

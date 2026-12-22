import { type Article, type Block, pictures, type Run } from "virtual:help";
import { Fragment, type MouseEvent } from "react";
import { Icon } from "../../ui/icon.tsx";
import styles from "./article.module.css";
import { goTo } from "./open.ts";
import { show } from "./steps.ts";

/** What makes it a link. Nothing goes there by it: another tab would be one of the user's browser, which the studio lets do nothing. */
const PAGES = { help: "?window=help#", studio: "./#", settings: "?window=settings#" };

function Link({ run }: { run: Extract<Run, { is: "link" }> }) {
  const { kind, to } = run;
  const words = <Runs runs={run.runs} />;
  if (kind === "out")
    return (
      <a href={to} target="_blank" rel="noreferrer">
        {words}
      </a>
    );
  const press = (event: MouseEvent) => {
    if (event.button > 1) return;
    event.preventDefault();
    if (kind === "help") show(to);
    else goTo(kind, to);
  };
  return (
    <a
      href={PAGES[kind] + to}
      className={kind === "help" ? undefined : styles.place}
      onClick={press}
      onAuxClick={press}
    >
      {words}
    </a>
  );
}

function Runs({ runs }: { runs: readonly Run[] }) {
  return runs.map((run, i) => {
    // biome-ignore lint/suspicious/noArrayIndexKey: what is written doesn't change.
    return <Fragment key={i}>{typeof run === "string" ? run : <One run={run} />}</Fragment>;
  });
}

function One({ run }: { run: Exclude<Run, string> }) {
  switch (run.is) {
    case "bold":
      return (
        <b>
          <Runs runs={run.runs} />
        </b>
      );
    case "soft":
      return (
        <em>
          <Runs runs={run.runs} />
        </em>
      );
    case "code":
      return <code>{run.text}</code>;
    case "keys":
      return (
        <span className={styles.keys}>
          {run.keys.map((key, i) => (
            <Fragment key={key}>
              {i > 0 && "+"}
              <kbd>{key}</kbd>
            </Fragment>
          ))}
        </span>
      );
    default:
      return <Link run={run} />;
  }
}

function Part({ block }: { block: Block }) {
  switch (block.is) {
    case "heading": {
      const Heading = block.level === 2 ? "h3" : "h4";
      return (
        <Heading id={`help-${block.id}`} tabIndex={-1}>
          {block.text}
        </Heading>
      );
    }
    case "text":
      return (
        <p>
          <Runs runs={block.runs} />
        </p>
      );
    case "note":
      return (
        <div className={`${styles.note} ${styles[block.kind]}`} role="note">
          <Icon name={block.kind} />
          <p>
            <Runs runs={block.runs} />
          </p>
        </div>
      );
    case "code":
      return <pre>{block.text}</pre>;
    case "picture":
      return <img src={pictures[block.src]} alt={block.alt} />;
    case "list": {
      const List = block.isNumbered ? "ol" : "ul";
      return (
        <List>
          {block.items.map((item, i) => (
            // biome-ignore lint/suspicious/noArrayIndexKey: what is written doesn't change.
            <li key={i}>
              <Runs runs={item} />
            </li>
          ))}
        </List>
      );
    }
    default:
      return (
        <table>
          <thead>
            <tr>
              {block.head.map((cell, i) => (
                // biome-ignore lint/suspicious/noArrayIndexKey: what is written doesn't change.
                <th key={i} scope="col">
                  <Runs runs={cell} />
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {block.rows.map((row, i) => (
              // biome-ignore lint/suspicious/noArrayIndexKey: what is written doesn't change.
              <tr key={i}>
                {row.map((cell, j) => (
                  // biome-ignore lint/suspicious/noArrayIndexKey: what is written doesn't change.
                  <td key={j}>
                    <Runs runs={cell} />
                  </td>
                ))}
              </tr>
            ))}
          </tbody>
        </table>
      );
  }
}

export function ArticlePage({ article }: { article: Article }) {
  return (
    <article className={styles.article} data-copy>
      <h2>{article.title}</h2>
      {article.blocks.map((block, i) => (
        // biome-ignore lint/suspicious/noArrayIndexKey: what is written doesn't change.
        <Part key={i} block={block} />
      ))}
    </article>
  );
}

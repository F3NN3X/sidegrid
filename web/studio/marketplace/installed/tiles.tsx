import type { IconName } from "../../../ui/icon.tsx";
import tiles from "../browse/tiles.module.css";
import { KINDS } from "../words.ts";
import { type Item, insideOf, kindsOf, madeBy, wordOf } from "./find.ts";
import { Cover } from "./looks.tsx";
import styles from "./tiles.module.css";

interface Props {
  label: string;
  items: readonly Item[];
  /** Each is a line and not a picture. */
  isList: boolean;
  chosen: string | undefined;
  /** The one that Tab leads to. The arrows go from there to the next. */
  first: string | undefined;
  onChoose: (id: string) => void;
}

const iconOf = (item: Item): IconName => KINDS.find(({ id }) => id === kindsOf(item)[0])?.icon ?? "marketplace";

function State({ item }: { item: Item }) {
  const state = wordOf(item);
  return state ? <b data-bad={state.isBad}>{state.word}</b> : null;
}

function Tile({ item }: { item: Item }) {
  const { own, listed } = item;
  const inside = insideOf(own);
  return (
    <>
      <Cover own={own} pictures={listed?.shown?.pictures} icon={iconOf(item)} />
      <span className={styles.names}>
        <b data-tip={own.title}>{own.title}</b>
        <small>{madeBy(own)}</small>
      </span>
      <small className={tiles.facts}>
        {inside && <span className={styles.inside}>{inside}</span>}
        <State item={item} />
      </small>
    </>
  );
}

function Line({ item }: { item: Item }) {
  const { own, listed } = item;
  return (
    <>
      <Cover own={own} pictures={listed?.shown?.pictures} icon={iconOf(item)} />
      <b className={styles.title} data-tip={own.title}>
        {own.title}
      </b>
      <span className={styles.by}>{own.author && `by ${own.author}`}</span>
      <span className={styles.version}>{own.version}</span>
      <span className={styles.what}>{insideOf(own)}</span>
      <span className={styles.state}>
        <State item={item} />
      </span>
    </>
  );
}

/** The installed packages as pictures or as lines. A press on one opens all there is of it. */
export function Tiles({ label, items, isList, chosen, first, onChoose }: Props) {
  const One = isList ? Line : Tile;
  return (
    <ul className={isList ? styles.lines : `${tiles.tiles} ${styles.tiles}`} aria-label={label}>
      {items.map((item) => {
        const { id } = item.own;
        return (
          <li key={id} className={isList ? styles.line : tiles.tile}>
            <button
              type="button"
              data-package={id}
              aria-pressed={id === chosen}
              tabIndex={id === first ? 0 : -1}
              onClick={() => onChoose(id)}
            >
              <One item={item} />
            </button>
          </li>
        );
      })}
    </ul>
  );
}

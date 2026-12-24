import type { WireMarketAccount, WireMarketPackage, WirePackage } from "../../../formats/types.ts";
import { Icon } from "../../../ui/icon.tsx";
import { isPaid, toGet } from "../market.ts";
import { downloadsOf, iconOf, priceOf } from "../words.ts";
import type { Mine } from "./find.ts";
import { Picture } from "./picture.tsx";
import styles from "./tiles.module.css";

/** How it is here, in a word. Undefined: it isn't. */
function stateOf(
  own: WirePackage | undefined,
  listed: WireMarketPackage,
): { word: string; isBad?: boolean } | undefined {
  if (!own || own.state === "missing")
    return listed.sidegrid === undefined ? undefined : { word: "Needs a newer Sidegrid", isBad: true };
  if (own.state === "pulled") return { word: "Taken back", isBad: true };
  if (own.state === "unvouched") return { word: "Not vouched for", isBad: true };
  if (own.state !== "ok") return { word: "Can't be used", isBad: true };
  return { word: toGet(own, listed) === "update" ? "Newer version" : "Installed" };
}

interface TileProps {
  one: WireMarketPackage;
  own: WirePackage | undefined;
  isBought: boolean;
  isLiked: boolean;
  isOn: boolean;
  /** Tab leads to it. */
  isFirst: boolean;
  onChoose: () => void;
}

function Tile({ one, own, isBought, isLiked, isOn, isFirst, onChoose }: TileProps) {
  const { id, title, publisher, verified, shown } = one;
  const state = stateOf(own, one);
  const cover = shown?.pictures[0];
  const price = isBought ? "Bought" : priceOf(one);
  return (
    <li className={styles.tile}>
      <button type="button" data-package={id} aria-pressed={isOn} tabIndex={isFirst ? 0 : -1} onClick={onChoose}>
        {cover && <Picture kind="cover" address={cover} icon={iconOf(one)} />}
        <span className={styles.head}>
          <Picture kind="icon" address={shown?.icon} icon={iconOf(one)} />
          <span className={styles.names}>
            <b data-tip={title}>{title}</b>
            <small>
              <span>by {publisher}</span>
              {verified && (
                <span role="img" aria-label="whom Themely knows" data-tip="Themely knows who this is">
                  <Icon name="shield" />
                </span>
              )}
            </small>
          </span>
          {isLiked && (
            <span
              className={styles.liked}
              role="img"
              aria-label="one of your favourites"
              data-tip="One of your favourites on Themely"
            >
              <Icon name="heart" />
            </span>
          )}
        </span>
        {shown?.about && <span className={styles.about}>{shown.about}</span>}
        <small className={styles.facts}>
          {shown?.rating && (
            <span role="img" aria-label={`${shown.rating.average.toFixed(1)} of 5 stars`}>
              <Icon name="star" />
              {shown.rating.average.toFixed(1)}
            </span>
          )}
          {shown?.downloads !== undefined && <span>{downloadsOf(shown.downloads)}</span>}
          {price && <span>{price}</span>}
          {state && <b data-bad={state.isBad}>{state.word}</b>}
        </small>
      </button>
    </li>
  );
}

interface Props {
  label: string;
  all: readonly WireMarketPackage[];
  mine: Mine;
  account: WireMarketAccount | undefined;
  chosen: string | undefined;
  onChoose: (id: string) => void;
}

/** The packages as pictures. Tab leads to one of them, and the arrows from there to the next. */
export function Tiles({ label, all, mine, account, chosen, onChoose }: Props) {
  const first = all.some(({ id }) => id === chosen) ? chosen : all[0]?.id;
  return (
    <ul className={styles.tiles} aria-label={label}>
      {all.map((one) => (
        <Tile
          key={one.id}
          one={one}
          own={mine.get(one.id)}
          isBought={isPaid(one) && account?.packages.includes(one.id) === true}
          isLiked={account?.library?.favorites.includes(one.id) === true}
          isOn={one.id === chosen}
          isFirst={one.id === first}
          onChoose={() => onChoose(one.id)}
        />
      ))}
    </ul>
  );
}

import { useState } from "react";
import type { WireMarket, WireMarketPackage, WirePackage } from "../../../formats/types.ts";
import { Button, Buttons } from "../../../ui/button.tsx";
import { Details, Group } from "../../../ui/details.tsx";
import { Dialog } from "../../../ui/dialog.tsx";
import { Icon } from "../../../ui/icon.tsx";
import { Note } from "../../../ui/note.tsx";
import { useWhen } from "../../draw/when.ts";
import { go } from "../../frame/address.ts";
import { Inside } from "../../frame/open/inside.tsx";
import { MayList } from "../../frame/open/package-question.tsx";
import { inWords } from "../../frame/save-as.ts";
import { Paid } from "../account/paid.tsx";
import { canGet } from "../account/standing.ts";
import type { Account } from "../account/use-account.ts";
import { GET, isPaid, toGet } from "../market.ts";
import { Rights } from "../rights.tsx";
import { downloadsOf, iconOf, KINDS, priceOf } from "../words.ts";
import styles from "./details.module.css";
import type { Mine } from "./find.ts";
import { Picture } from "./picture.tsx";

/** So many versions are told at once. */
const FEW = 3;

const Out = ({ to, children }: { to: string; children: string }) => (
  <a href={to} target="_blank" rel="noreferrer">
    {children}
  </a>
);

/** Its pictures: one of them, and a press shows it as large as there is room for. */
function Pictures({ one }: { one: WireMarketPackage }) {
  const all = one.shown?.pictures ?? [];
  const [at, setAt] = useState(0);
  const [isLarge, setLarge] = useState(false);
  const now = all[at] ?? all[0];
  if (!now) return null;
  const icon = iconOf(one);
  const step = (by: number) => setAt((at + by + all.length) % all.length);
  return (
    <>
      <div className={styles.pictures}>
        <button type="button" aria-label="Enlarge image" onClick={() => setLarge(true)}>
          <Picture kind="cover" address={now} icon={icon} />
        </button>
        {all.length > 1 && (
          <div className={styles.others}>
            {all.map((address, i) => (
              <button
                key={address}
                type="button"
                aria-label={`Picture ${i + 1} of ${all.length}`}
                aria-pressed={address === now}
                onClick={() => setAt(i)}
              >
                <Picture kind="cover" address={address} icon={icon} />
              </button>
            ))}
          </div>
        )}
      </div>
      {isLarge && (
        <Dialog
          isWide
          title={all.length > 1 ? `${one.title}, picture ${at + 1} of ${all.length}` : one.title}
          onClose={() => setLarge(false)}
          foot={
            all.length > 1 && (
              <>
                <Button onClick={() => step(-1)}>Previous</Button>
                <Button onClick={() => step(1)}>Next</Button>
              </>
            )
          }
        >
          <Picture kind="whole" address={now} icon={icon} />
        </Dialog>
      )}
    </>
  );
}

function Changes({ changes }: { changes: NonNullable<WireMarketPackage["shown"]>["changes"] }) {
  const when = useWhen();
  const list = (some: typeof changes) => (
    <ul className={styles.changes}>
      {some.map(({ version, text, at }) => (
        <li key={version}>
          <b>{version}</b> <small>{when(at, "day")}</small>
          <p className={styles.written}>{text}</p>
        </li>
      ))}
    </ul>
  );
  return (
    <Group title="What's new">
      {list(changes.slice(0, FEW))}
      {changes.length > FEW && (
        <details>
          <summary>Earlier versions</summary>
          {list(changes.slice(FEW))}
        </details>
      )}
    </Group>
  );
}

interface Props {
  one: WireMarketPackage;
  market: WireMarket;
  /** The packages that are here, this one too when it is. */
  mine: Mine;
  account: Account;
  /** Gets it: the question comes first. */
  onGet: (one: WireMarketPackage) => void;
  /** Has it tried before it is installed. */
  onTry: (one: WireMarketPackage) => void;
  /** Opens the account, which says why it is needed for this one. */
  onSignIn: () => void;
  /** Its screens are looked at, to make copies of them. */
  onScreens: (own: WirePackage) => void;
  onClose: () => void;
}

/** One package on Themely, with all there is to say of it before it is installed. */
export function PackageDetails({ one, market, mine, account, onGet, onTry, onSignIn, onScreens, onClose }: Props) {
  const when = useWhen();
  const { id, title, version, publisher, verified, shown } = one;
  const own = mine.get(id);
  const isHere = own !== undefined && own.state !== "missing";
  const get = toGet(own, one);
  const price = priceOf(one);
  const screens = own?.state === "ok" ? (own.inside?.screens.length ?? 0) : 0;
  const goesBy = shown?.author && shown.author.toLowerCase() !== publisher.toLowerCase() ? shown.author : undefined;
  const released = when(shown?.released, "day");
  const facts = [
    shown?.rating && `${shown.rating.average.toFixed(1)} of 5 stars from ${shown.rating.count}`,
    shown?.downloads !== undefined && downloadsOf(shown.downloads),
    price,
  ].filter(Boolean);
  return (
    <Details title={title} about={`${version} by ${publisher}`} help="packages/find-one-on-themely" onClose={onClose}>
      <Group>
        {title.length > 30 && <b className={styles.whole}>{title}</b>}
        {shown?.about && <p className={styles.whole}>{shown.about}</p>}
        {facts.length > 0 && <p className={styles.dim}>{facts.join(", ")}</p>}
        {account.now?.library?.favorites.includes(id) && (
          <p className={styles.liked}>
            <Icon name="heart" />
            <span>One of your favourites.</span>
            {shown?.url && <Out to={shown.url}>Manage on Themely</Out>}
          </p>
        )}
        {own?.say && (
          <Note kind="alert">
            <p>{own.say}</p>
          </Note>
        )}
        {one.sidegrid !== undefined && (
          <Note>
            <p>{`Update Sidegrid to ${one.sidegrid} or later to install this package.`}</p>
          </Note>
        )}
        {isPaid(one) && (get !== undefined || account.now?.back.includes(id)) && (
          <Paid
            {...{ one, account, isHere, onSignIn }}
            isWanted={get !== undefined && one.sidegrid === undefined && !market.old}
          />
        )}
        {get === undefined && own?.state === "ok" && <p>{`Version ${own.version} is installed.`}</p>}
        {get === "update" && <p>{`You have version ${own?.version}.`}</p>}
        <Buttons>
          {get && one.sidegrid === undefined && (!isPaid(one) || canGet(one, market, account.now)) && (
            <Button kind="main" icon="download" disabled={market.old} onClick={() => onGet(one)}>
              {GET[get](one)}
            </Button>
          )}
          {one.tries && !isHere && (
            <Button disabled={market.old} onClick={() => onTry(one)}>
              Preview
            </Button>
          )}
          {own && screens > 0 && (
            <Button onClick={() => onScreens(own)}>{screens === 1 ? "Use its screen" : "Use its screens"}</Button>
          )}
          {isHere && <Button onClick={() => go("marketplace", "installed", id)}>View in Installed</Button>}
        </Buttons>
        {one.moves && <p>May contain animation and flashing effects.</p>}
        <Pictures one={one} />
      </Group>
      <Group title="Contents">
        {own?.inside ? (
          <Inside inside={own.inside} />
        ) : (
          <ul className={styles.list}>
            {KINDS.filter((kind) => one.kinds.includes(kind.id)).map((kind) => (
              <li key={kind.id}>{kind.inside}</li>
            ))}
          </ul>
        )}
      </Group>
      <Group title="Permissions">
        {one.may.length > 0 ? <MayList may={one.may} /> : <p>No permissions requested.</p>}
      </Group>
      {one.needs.length > 0 && (
        <Group title="Requirements">
          <ul className={styles.list}>
            {one.needs.map((need) => (
              <li key={need.id}>{`${need.title} ${need.version} or newer`}</li>
            ))}
          </ul>
          <p className={styles.dim}>Missing packages install automatically.</p>
        </Group>
      )}
      {shown && (shown.description.trim() !== shown.about.trim() || shown.tags.length > 0) && (
        <Group title="Author's description">
          <p className={styles.written}>{shown.description}</p>
          {shown.tags.length > 0 && <p className={styles.dim}>{`Tags: ${shown.tags.join(", ")}`}</p>}
        </Group>
      )}
      {shown && shown.changes.length > 0 && <Changes changes={shown.changes} />}
      <Group title="Author">
        <p className={styles.whole}>
          {`It is by ${publisher}${goesBy ? `, who goes by ${goesBy}` : ""}. ${verified ? "Themely knows who that is." : "Themely doesn't know who that is."}`}
        </p>
        <p>{one.reviewed === "person" ? "Reviewed by Themely staff." : "Checked automatically by Themely."}</p>
        <p className={styles.dim}>
          {[`Version ${version}`, released && `from ${released}`, inWords(one.size)].filter(Boolean).join(", ")}
        </p>
        <p className={styles.dim}>
          Package ID <code>{id}</code>
        </p>
        {own && <Rights own={own} />}
        {shown?.url && <Out to={shown.url}>View on Themely</Out>}
        {shown?.authorUrl && <Out to={shown.authorUrl}>Author profile</Out>}
      </Group>
    </Details>
  );
}

import { type FormEvent, Fragment, useRef } from "react";
import type { WireMarket, WireMarketAccount, WireMarketPackage, WirePackage } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { Text } from "../../../ui/field.tsx";
import { Icon } from "../../../ui/icon.tsx";
import { Empty, Note } from "../../../ui/note.tsx";
import { Parts } from "../../../ui/parts.tsx";
import { Rows } from "../../../ui/rows.tsx";
import { offerFile, useOffer } from "../../frame/open/offer.ts";
import { PackageQuestion } from "../../frame/open/package-question.tsx";
import { Why } from "../../frame/open/why.tsx";
import { lookNow, useUpdates } from "../../frame/package-updates.ts";
import { ask, send } from "../../server.ts";
import { canGet, sayStanding, standingOf } from "../account/standing.ts";
import { GET, isPaid, toGet } from "../market.ts";
import type { Here } from "../packages.ts";
import styles from "./installed.module.css";
import { News } from "./news.tsx";
import { Package } from "./package.tsx";

/** From a publisher, and what somebody exported or was a file by itself. */
const GROUPS = [
  { title: "Installed packages", about: undefined, isShared: false },
  {
    title: "Shared files",
    about: "Somebody exported these, or they were a file by themselves. No publisher stands behind them.",
    isShared: true,
  },
];

interface Props {
  here: Here & { packages: WirePackage[] };
  /** Undefined until it is known. */
  market: WireMarket | undefined;
  /** Undefined until it is known. */
  account: WireMarketAccount | undefined;
  /** One that is looked for. */
  asked: string | undefined;
  /** Gets one from Themely: the question comes first. */
  onGet: (one: WireMarketPackage) => void;
  onScreens: (own: WirePackage) => void;
}

/** What is installed, installing it from a file or a folder, and removing it. */
export function Installed({ here: { packages, unread, look }, market, account, asked, onGet, onScreens }: Props) {
  const file = useRef<HTMLInputElement>(null);
  const updates = useUpdates();
  const { offer, said, busy, act, install, cancel, choose } = useOffer(look);

  const chooseFile = async () => {
    const chosen = file.current?.files?.[0];
    if (!chosen) return;
    await choose(() => offerFile(chosen));
    // The same file can be chosen again.
    if (file.current) file.current.value = "";
  };

  const chooseFolder = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    const folder = String(new FormData(event.currentTarget).get("folder") ?? "");
    void choose(() => send("POST", "/api/package-folder", { folder }));
  };

  const remove = (id: string, data: boolean) =>
    act("Removing…", () => ask(`/api/packages/${id}${data ? "?data=true" : ""}`, { method: "DELETE" }));

  const startOver = () => act("Starting again…", () => ask("/api/package-list", { method: "POST" }));

  /** What Themely has of it that can be installed now. */
  const newer = (own: WirePackage) => {
    const listed = market?.packages.find(({ id }) => id === own.id);
    const get = listed && toGet(own, listed);
    if (!market || !listed) return {};
    const standing = isPaid(listed) ? standingOf(listed, account) : undefined;
    if (standing && standing !== "bought" && (get || standing === "back")) return { paid: sayStanding(standing, true) };
    if (!get || !canGet(listed, market, account)) return {};
    return { newer: GET[get](listed), onNewer: () => onGet(listed) };
  };

  const isLookedFor = asked !== undefined && !offer && !packages.some(({ id }) => id === asked);
  return (
    <Parts>
      <section className={styles.packages}>
        <h2>Packages</h2>
        <div className={styles.ways} data-help="own-packages/from-a-file-or-a-folder">
          <label className={styles.file} data-off={busy !== "" || undefined}>
            <Icon name="upload" />
            Install from a file
            <input ref={file} type="file" accept=".sidegrid" onChange={chooseFile} disabled={busy !== ""} />
          </label>
          <form onSubmit={chooseFolder}>
            <Text name="folder" aria-label="Folder of a package" placeholder="Or the folder of a package" required />
            <Button type="submit" disabled={busy !== ""}>
              Look
            </Button>
          </form>
        </div>
        {unread && (
          <Note kind="alert">
            <p>{unread.say}</p>
            {unread.broken && (
              <Button onClick={startOver} disabled={busy !== ""}>
                Start with an empty list
              </Button>
            )}
          </Note>
        )}
        {busy && <Note kind="status">{busy}</Note>}
        {said && <Why said={said} />}
        {offer && offer.ask !== "no" && (
          <div data-help="own-packages/from-a-file-or-a-folder">
            <PackageQuestion
              key={offer.offer}
              offer={offer}
              busy={busy !== ""}
              onYes={(remove) => install(offer, true, remove)}
              onNo={cancel}
            />
          </div>
        )}
        {packages.length > 0 && updates && <News told={updates} />}
        {packages.length === 0 && !offer && !unread && (
          <Empty icon="marketplace" title="Nothing is installed yet">
            <p>
              A package brings widgets, themes, screens or a new data source. Get one from Themely, or open a file that
              ends in .sidegrid.
            </p>
          </Empty>
        )}
        {isLookedFor && (
          <Note>
            <p>{`${asked} isn't installed. Install it from its file: what you have of it is as before then, with all its settings.`}</p>
          </Note>
        )}
        {GROUPS.map(({ title, about, isShared }) => {
          const some = packages.filter(({ shared }) => shared === isShared);
          if (some.length === 0) return null;
          return (
            <Fragment key={title}>
              {about && (
                <div className={styles.group}>
                  <h3>{title}</h3>
                  <p>{about}</p>
                </div>
              )}
              <Rows label={title}>
                {some.map((own) => (
                  <Package
                    key={own.id}
                    own={own}
                    pictures={market?.packages.find(({ id }) => id === own.id)?.shown?.pictures}
                    on={own.id === asked}
                    busy={busy !== ""}
                    onLook={() => choose(() => ask(`/api/packages/${own.id}/offer`, { method: "POST" }))}
                    onUpdate={() => file.current?.click()}
                    onScreens={() => onScreens(own)}
                    {...newer(own)}
                    update={updates?.packages.find(({ id }) => id === own.id)}
                    onAgain={updates?.looking ? undefined : () => void lookNow()}
                    onRemove={(data) => remove(own.id, data)}
                  />
                ))}
              </Rows>
            </Fragment>
          );
        })}
      </section>
    </Parts>
  );
}

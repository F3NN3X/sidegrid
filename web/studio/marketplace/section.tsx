import { type FormEvent, Fragment, useCallback, useRef, useState } from "react";
import type { WirePackage, WirePackages } from "../../formats/types.ts";
import { Button } from "../../ui/button.tsx";
import { Dialog } from "../../ui/dialog.tsx";
import { Text } from "../../ui/field.tsx";
import { Icon } from "../../ui/icon.tsx";
import { Empty, Note } from "../../ui/note.tsx";
import { Parts } from "../../ui/parts.tsx";
import { Rows } from "../../ui/rows.tsx";
import { useEvery } from "../frame/every.ts";
import { Layout } from "../frame/layout.tsx";
import { offerFile, useOffer, whyNot } from "../frame/open/offer.ts";
import { PackageQuestion } from "../frame/open/package-question.tsx";
import { UseScreen } from "../frame/open/use-screen.tsx";
import { Why } from "../frame/open/why.tsx";
import type { SectionProps } from "../frame/sections.ts";
import { Top } from "../frame/top.tsx";
import { Waiting } from "../frame/waiting.tsx";
import { ask, send } from "../server.ts";
import { Package } from "./package.tsx";
import styles from "./section.module.css";

const EVERY = 5000;
/** From a publisher, and what somebody exported or was a file by itself. */
const GROUPS = [
  { title: "Installed packages", about: undefined, isShared: false },
  {
    title: "Shared files",
    about: "Somebody exported these, or they were a file by themselves. No publisher stands behind them.",
    isShared: true,
  },
];

/** What is installed, and installing and removing it. The address names a package that is looked for: `#marketplace/acme.box`. */
export default function Marketplace({ rest: [asked] }: SectionProps) {
  const [packages, setPackages] = useState<WirePackage[]>();
  /** Why nobody can say what is installed, and whether that is for good. */
  const [unread, setUnread] = useState<{ say: string; broken: boolean }>();
  /** The one whose screens are looked at. */
  const [shown, setShown] = useState<WirePackage>();
  const file = useRef<HTMLInputElement>(null);
  const last = useRef(0);

  const look = useCallback(async () => {
    const mine = ++last.current;
    try {
      const answer = await ask("/api/packages");
      const told = answer.ok ? ((await answer.json()) as WirePackages) : await whyNot(answer);
      // Asked for again since: what comes then is newer than this.
      if (mine !== last.current) return;
      if ("packages" in told) {
        setPackages(told.packages);
        setUnread(told.broken === undefined ? undefined : { say: told.broken, broken: true });
      } else {
        setPackages([]);
        setUnread({ say: told.say, broken: false });
      }
    } catch {
      // It is asked for again soon.
    }
  }, []);

  useEvery(EVERY, look);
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

  if (!packages) {
    return (
      <>
        <Top title="Marketplace" />
        <Layout>
          <Waiting />
        </Layout>
      </>
    );
  }
  const isLookedFor = asked !== undefined && !offer && !packages.some(({ id }) => id === asked);
  return (
    <>
      <Top title="Marketplace" about="What is installed" />
      <Layout>
        <Parts>
          <section className={styles.packages}>
            <h2>Packages</h2>
            <div className={styles.ways}>
              <label className={styles.file} data-off={busy !== "" || undefined}>
                <Icon name="upload" />
                Install from a file
                <input ref={file} type="file" accept=".sidegrid" onChange={chooseFile} disabled={busy !== ""} />
              </label>
              <form onSubmit={chooseFolder}>
                <Text
                  name="folder"
                  aria-label="Folder of a package"
                  placeholder="Or the folder of a package"
                  required
                />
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
              <PackageQuestion
                key={offer.offer}
                offer={offer}
                busy={busy !== ""}
                onYes={(remove) => install(offer, true, remove)}
                onNo={cancel}
              />
            )}
            {packages.length === 0 && !offer && !unread && (
              <Empty icon="marketplace" title="Nothing is installed yet">
                <p>
                  A package brings widgets, themes, screens or a new data source. It is a file that ends in .sidegrid.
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
                        on={own.id === asked}
                        busy={busy !== ""}
                        onLook={() => choose(() => ask(`/api/packages/${own.id}/offer`, { method: "POST" }))}
                        onUpdate={() => file.current?.click()}
                        onScreens={() => setShown(own)}
                        onRemove={(data) => remove(own.id, data)}
                      />
                    ))}
                  </Rows>
                </Fragment>
              );
            })}
          </section>
        </Parts>
      </Layout>
      {shown && (
        <Dialog
          title={`Screens of ${shown.title}`}
          onClose={() => setShown(undefined)}
          foot={<Button onClick={() => setShown(undefined)}>Close</Button>}
        >
          {shown.inside?.screens.map(({ id }) => (
            <UseScreen key={id} name={`${shown.id}/${id}`} onDone={() => setShown(undefined)} />
          ))}
        </Dialog>
      )}
    </>
  );
}

import { type FormEvent, useCallback, useRef, useState } from "react";
import type { WireError, WireOffer, WirePackage, WirePackages } from "../../formats/types.ts";
import { Button } from "../../ui/button.tsx";
import { Text } from "../../ui/field.tsx";
import { Icon } from "../../ui/icon.tsx";
import { Empty, Note } from "../../ui/note.tsx";
import { Parts } from "../../ui/parts.tsx";
import { Rows } from "../../ui/rows.tsx";
import { useEvery } from "../frame/every.ts";
import { Layout } from "../frame/layout.tsx";
import { say } from "../frame/messages.tsx";
import { Top } from "../frame/top.tsx";
import { Waiting } from "../frame/waiting.tsx";
import { ask, send } from "../server.ts";
import { Package } from "./package.tsx";
import { PackageQuestion } from "./package-question.tsx";
import styles from "./section.module.css";

const EVERY = 5000;
const GONE = "The server doesn't answer.";
/** With these the server still has what was chosen, so the user can say yes again. */
const AGAIN = ["busy", "full", "read-only", "halfway", "failed", "gone"];

/** Why it was refused, and what is wrong in the package. */
interface Said {
  code: string;
  say: string;
  problems: string[];
  /** How many more there are. */
  more: number;
}

async function whyNot(answer: Response): Promise<Said> {
  const { error } = (await answer.json()) as WireError;
  const problems = (error.findings ?? []).map((finding) => finding.problem);
  return { code: error.code, say: error.say, problems, more: error.more ?? 0 };
}

/** What is installed, and installing and removing it. */
export default function Marketplace() {
  const [packages, setPackages] = useState<WirePackage[]>();
  /** Why nobody can say what is installed, and whether that is for good. */
  const [unread, setUnread] = useState<{ say: string; broken: boolean }>();
  const [offer, setOffer] = useState<WireOffer>();
  const [said, setSaid] = useState<Said>();
  /** What goes on, in a word. */
  const [busy, setBusy] = useState("");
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

  /** Does it, and says why when it isn't done. Gives the answer, or that. */
  const act = async (word: string, doing: () => Promise<Response>): Promise<Response | Said> => {
    setBusy(word);
    setSaid(undefined);
    let why: Said = { code: "gone", say: GONE, problems: [], more: 0 };
    try {
      const answer = await doing();
      if (answer.ok) return answer;
      why = await whyNot(answer);
    } catch {
      // The server can be gone for a moment.
    } finally {
      setBusy("");
      void look();
    }
    setSaid(why);
    return why;
  };

  const install = async (offer: WireOffer, yes: boolean, remove?: boolean) => {
    const done = await act("Installing…", () =>
      send("POST", `/api/package-offers/${offer.offer}`, { yes, delete: remove }),
    );
    if (done instanceof Response) say(`${offer.title} is installed.`);
    if (done instanceof Response || !AGAIN.includes(done.code)) setOffer(undefined);
  };

  const cancel = (offer: WireOffer | undefined) => {
    setOffer(undefined);
    if (offer) ask(`/api/package-offers/${offer.offer}`, { method: "DELETE" }).catch(() => {});
  };

  const choose = async (doing: () => Promise<Response>) => {
    cancel(offer);
    const answer = await act("Looking at it…", doing);
    if (!(answer instanceof Response)) return;
    const chosen = (await answer.json()) as WireOffer;
    setOffer(chosen);
    // Only a newer one that does nothing more goes in as it is.
    if (chosen.ask === "no") await install(chosen, false);
  };

  const chooseFile = async () => {
    const chosen = file.current?.files?.[0];
    if (!chosen) return;
    await choose(() => ask("/api/packages", { method: "POST", body: chosen }));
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
            {said && (
              <Note kind="alert">
                <p>{said.say}</p>
                {said.problems.length > 0 && (
                  <details>
                    <summary>What is wrong</summary>
                    <ul>
                      {[...new Set(said.problems)].map((problem) => (
                        <li key={problem}>{problem}</li>
                      ))}
                      {said.more > 0 && <li>And {said.more} more.</li>}
                    </ul>
                  </details>
                )}
              </Note>
            )}
            {offer && offer.ask !== "no" && (
              <PackageQuestion
                key={offer.offer}
                offer={offer}
                busy={busy !== ""}
                onYes={(remove) => install(offer, true, remove)}
                onNo={() => cancel(offer)}
              />
            )}
            {packages.length === 0 && !offer && !unread && (
              <Empty icon="marketplace" title="Nothing is installed yet">
                <p>
                  A package brings widgets, themes, screens or a new data source. It is a file that ends in .sidegrid.
                </p>
              </Empty>
            )}
            <Rows label="Installed packages">
              {packages.map((own) => (
                <Package
                  key={own.id}
                  own={own}
                  busy={busy !== ""}
                  onLook={() => choose(() => ask(`/api/packages/${own.id}/offer`, { method: "POST" }))}
                  onRemove={(data) => remove(own.id, data)}
                />
              ))}
            </Rows>
          </section>
        </Parts>
      </Layout>
    </>
  );
}

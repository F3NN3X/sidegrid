import { type FormEvent, useCallback, useEffect, useRef, useState } from "react";
import type { WireError, WireOffer, WirePackage, WirePackages } from "../formats/types.ts";
import { MayList, PackageQuestion } from "./package-question.tsx";
import { ask, onServer, send } from "./server.ts";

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
export function Packages() {
  const [packages, setPackages] = useState<WirePackage[]>();
  /** Why nobody can say what is installed, and whether that is for good. */
  const [unread, setUnread] = useState<{ say: string; broken: boolean }>();
  const [offer, setOffer] = useState<WireOffer>();
  const [said, setSaid] = useState<Said>();
  /** What goes on, in a word. */
  const [busy, setBusy] = useState("");
  /** The id of the one that goes when the user says yes, and whether what it kept goes too. */
  const [leaving, setLeaving] = useState<string>();
  const [data, setData] = useState(false);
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

  useEffect(() => {
    let there = false;
    const stop = onServer(() => {
      there = true;
      void look();
    });
    const timer = setInterval(() => there && void look(), EVERY);
    return () => {
      stop();
      clearInterval(timer);
    };
  }, [look]);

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

  const remove = async (id: string) => {
    await act("Removing…", () => ask(`/api/packages/${id}${data ? "?data=true" : ""}`, { method: "DELETE" }));
    setLeaving(undefined);
  };

  const startOver = () => act("Starting again…", () => ask("/api/package-list", { method: "POST" }));

  if (!packages) return null;
  return (
    <section>
      <h2>Packages</h2>
      {unread && (
        <p role="alert">
          {unread.say}{" "}
          {unread.broken && (
            <button type="button" onClick={startOver} disabled={busy !== ""}>
              Start with an empty list
            </button>
          )}
        </p>
      )}
      <p>
        <label>
          Install from a file{" "}
          <input ref={file} type="file" accept=".sidegrid" onChange={chooseFile} disabled={busy !== ""} />
        </label>
      </p>
      <form onSubmit={chooseFolder}>
        <input name="folder" aria-label="Folder of a package" placeholder="Or the folder of a package" required />{" "}
        <button type="submit" disabled={busy !== ""}>
          Look
        </button>
      </form>
      {busy && <p role="status">{busy}</p>}
      {said && (
        <div role="alert">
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
        </div>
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
      <table>
        <tbody>
          {packages.map((own) => (
            <tr key={own.id} title={own.id}>
              <td>{own.title}</td>
              <td>{own.version}</td>
              <td>{own.author}</td>
              <td>
                {own.say}{" "}
                {own.state === "changed" && (
                  <button
                    type="button"
                    onClick={() => choose(() => ask(`/api/packages/${own.id}/offer`, { method: "POST" }))}
                    disabled={busy !== ""}
                  >
                    Look at it
                  </button>
                )}
                {own.may.length > 0 && (
                  <details>
                    <summary>What it does</summary>
                    <MayList may={own.may} />
                  </details>
                )}
              </td>
              <td>
                {leaving === own.id ? (
                  <>
                    Remove {own.title}? Screens and widgets that use it stay empty.{" "}
                    {own.kept && (
                      <label>
                        <input type="checkbox" checked={data} onChange={(event) => setData(event.target.checked)} />{" "}
                        Also remove what it kept, and its connections with their keys
                      </label>
                    )}{" "}
                    <button type="button" onClick={() => remove(own.id)} disabled={busy !== ""}>
                      Remove
                    </button>{" "}
                    <button type="button" onClick={() => setLeaving(undefined)}>
                      Keep
                    </button>
                  </>
                ) : (
                  <button
                    type="button"
                    onClick={() => {
                      setLeaving(own.id);
                      setData(false);
                    }}
                  >
                    Remove
                  </button>
                )}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </section>
  );
}

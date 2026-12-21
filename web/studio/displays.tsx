import { type FormEvent, useCallback, useEffect, useState } from "react";
import type { Displays as Document, Settings, WireDisplays, WireFiles, WireRemotes } from "../formats/types.ts";
import { ask, onServer } from "./server.ts";

const EVERY = 2000;
const NEW = "new display";
const REMOTE = "remote";

interface Known {
  displays: WireDisplays["displays"];
  remotes: WireRemotes["remotes"];
  /** What each display is set to show. */
  set: Map<string, string | undefined>;
  screens: { name: string; title: string }[];
  others: boolean;
}

async function get<T>(path: string): Promise<T | undefined> {
  const answer = await ask(path);
  if (answer.status === 404) return undefined;
  if (!answer.ok) throw new Error(answer.statusText);
  return (await answer.json()) as T;
}

async function read(): Promise<Known> {
  const [displays, remotes, document, screens, settings] = await Promise.all([
    get<WireDisplays>("/api/displays"),
    get<WireRemotes>("/api/remotes"),
    get<Document>("/api/files/displays"),
    get<WireFiles>("/api/files/screens"),
    get<Settings>("/api/files/settings"),
  ]);
  return {
    displays: displays?.displays ?? [],
    remotes: remotes?.remotes ?? [],
    set: new Map(document?.displays?.map((d) => [d.id, d.screen])),
    screens: (screens?.files ?? []).map((f) => ({ name: `mine/${f.id}`, title: f.title ?? f.id })),
    others: settings?.network?.others === true,
  };
}

/** Has a display show another screen: the file as it is now, with that changed. */
async function choose(id: string, screen: string): Promise<Response> {
  const answer = await ask("/api/files/displays");
  if (!answer.ok) return answer;
  const document = (await answer.json()) as Document;
  const displays = document.displays.map((display) => {
    // Left out, it is not written: the settings say what it shows.
    return display.id === id ? { ...display, screen: screen || undefined } : display;
  });
  return ask("/api/files/displays", {
    method: "PUT",
    headers: { "content-type": "application/json", "If-Match": answer.headers.get("etag") ?? "" },
    body: JSON.stringify({ ...document, displays }),
  });
}

/** The displays and the remotes: letting them in by the code they show, what each shows, and sending them away. */
export function Displays() {
  const [known, setKnown] = useState<Known>();
  const [said, setSaid] = useState("");
  const [kind, setKind] = useState(NEW);

  const look = useCallback(async () => {
    try {
      setKnown(await read());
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

  /** Does it, and says why when it isn't done. */
  const act = async (doing: Promise<Response>) => {
    let done = false;
    try {
      const answer = await doing;
      done = answer.ok;
      setSaid(done ? "" : ((await answer.json()) as { say: string }).say);
    } catch {
      setSaid("The server doesn't answer.");
    }
    await look();
    return done;
  };

  const letIn = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    const form = event.currentTarget;
    const typed = new FormData(form);
    const title = String(typed.get("title") ?? "").trim();
    const body = {
      code: typed.get("code"),
      ...(title && { title }),
      ...(kind !== NEW && kind !== REMOTE && { display: kind }),
    };
    const path = kind === REMOTE ? "/api/remotes/pair" : "/api/displays/pair";
    const headers = { "content-type": "application/json" };
    if (await act(ask(path, { method: "POST", headers, body: JSON.stringify(body) }))) {
      form.reset();
      setKind(NEW);
    }
  };

  const remove = (path: string) => act(ask(path, { method: "DELETE" }));

  if (!known) return null;
  return (
    <section>
      <h2>Displays</h2>
      <p>
        {known.others
          ? "Other devices on your network can open the page of a display. It shows them a code and nothing else until you let them in here. The studio opens on this PC only. What goes over the network isn't encrypted."
          : "Only this PC can open the page of a display."}
      </p>
      <p>
        The address of a display that is let in has its key: whoever has the address has the key. Pairing it again gives
        it another one.
      </p>
      <form onSubmit={letIn}>
        <input name="code" aria-label="Code" placeholder="Code" maxLength={20} autoComplete="off" required />
        <select aria-label="What it is" value={kind} onChange={(event) => setKind(event.target.value)}>
          <option value={NEW}>A new display</option>
          {known.displays.map((display) => (
            <option key={display.id} value={display.id}>
              {display.title}
            </option>
          ))}
          <option value={REMOTE}>A remote</option>
        </select>
        {(kind === NEW || kind === REMOTE) && (
          <input name="title" aria-label="Name" placeholder="Name" maxLength={60} />
        )}
        <button type="submit">Let in</button>
      </form>
      {said && <p role="alert">{said}</p>}
      <table>
        <tbody>
          {known.displays.map((display) => {
            const set = known.set.get(display.id) ?? "";
            const isOther = set !== "" && !known.screens.some((s) => s.name === set);
            return (
              <tr key={display.id}>
                <td>{display.title}</td>
                <td>{!display.paired ? "Not paired" : display.connections > 0 ? "Connected" : "Not connected"}</td>
                <td>
                  <select
                    aria-label={`Screen of ${display.title}`}
                    value={set}
                    onChange={(event) => act(choose(display.id, event.target.value))}
                  >
                    <option value="">As the settings say</option>
                    {isOther && <option value={set}>{set}</option>}
                    {known.screens.map((screen) => (
                      <option key={screen.name} value={screen.name}>
                        {screen.title}
                      </option>
                    ))}
                  </select>
                </td>
                <td>{display.pages.find((p) => p.id === display.page)?.title}</td>
                <td>
                  {display.paired && (
                    <button type="button" onClick={() => remove(`/api/displays/${display.id}/key`)}>
                      Send away
                    </button>
                  )}
                </td>
              </tr>
            );
          })}
          {known.remotes.map((remote) => (
            <tr key={remote.id}>
              <td>{remote.title}</td>
              <td>Remote</td>
              <td />
              <td />
              <td>
                <button type="button" onClick={() => remove(`/api/remotes/${remote.id}`)}>
                  Send away
                </button>
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </section>
  );
}

import { useCallback, useState } from "react";
import type { Displays as Document, Settings, WireDisplays, WireFiles, WireRemotes } from "../../formats/types.ts";
import { Button } from "../../ui/button.tsx";
import { Choice } from "../../ui/choice.tsx";
import type { State } from "../../ui/dot.tsx";
import { Empty, Note } from "../../ui/note.tsx";
import { Parts } from "../../ui/parts.tsx";
import { Row, Rows } from "../../ui/rows.tsx";
import { useEvery } from "../frame/every.ts";
import { Layout } from "../frame/layout.tsx";
import { say } from "../frame/messages.tsx";
import { Top } from "../frame/top.tsx";
import { Waiting } from "../frame/waiting.tsx";
import { ask, whyNot } from "../server.ts";
import { LetIn, PAGE } from "./let-in.tsx";
import styles from "./section.module.css";

const EVERY = 2000;

type Display = WireDisplays["displays"][number];

interface Known {
  displays: Display[];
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

function wordsOf(display: Display): [State, string] {
  if (!display.paired) return ["none", "Not paired"];
  if (display.connections === 0) return ["none", "Not connected"];
  const page = display.pages.find((p) => p.id === display.page)?.title;
  return ["ok", page ? `Connected, shows ${page}` : "Connected"];
}

/** The displays and the remotes: letting them in by the code they show, what each shows, and sending them away. */
export default function Screens() {
  const [known, setKnown] = useState<Known>();
  const [said, setSaid] = useState("");
  /** The form that lets one in is open: for a new one, or for the one with this id. */
  const [letting, setLetting] = useState<true | string>();

  const look = useCallback(async () => {
    try {
      setKnown(await read());
    } catch {
      // It is asked for again soon.
    }
  }, []);
  useEvery(EVERY, look);

  /** Does it, and says why when it isn't done. */
  const act = async (doing: Promise<Response>, done?: string) => {
    try {
      const answer = await doing;
      setSaid(answer.ok ? "" : await whyNot(answer));
      if (answer.ok && done) say(done);
    } catch {
      setSaid("The server doesn't answer.");
    }
    await look();
  };
  const sendAway = (path: string, title: string) => act(ask(path, { method: "DELETE" }), `${title} is sent away.`);

  const add = (
    <Button kind="main" icon="plus" disabled={!known} onClick={() => setLetting(true)}>
      Add a display
    </Button>
  );
  if (!known) {
    return (
      <>
        <Top title="Screens">{add}</Top>
        <Layout>
          <Waiting />
        </Layout>
      </>
    );
  }
  const { displays, remotes, others } = known;
  const screens = known.screens.map(({ name, title }) => ({ value: name, title }));
  const options = [{ value: "", title: "As the settings say" }, ...screens];
  const live = displays.filter((display) => display.connections > 0).length;
  return (
    <>
      <Top title="Screens" about={displays.length > 0 ? `${live} of ${displays.length} displays on` : undefined}>
        {add}
      </Top>
      <Layout>
        {said && <Note kind="alert">{said}</Note>}
        {displays.length + remotes.length === 0 ? (
          <Empty icon="monitor" title="No display yet">
            <p>
              Open <code>{PAGE}</code> in a browser on this PC
              {others && ", or with this PC's name on another device"}. It shows a code, and with that code you let it
              in here.
            </p>
          </Empty>
        ) : (
          <Parts>
            {displays.length > 0 && (
              <section>
                <h2>Displays</h2>
                <Rows label="Displays">
                  {displays.map((display) => {
                    const [state, words] = wordsOf(display);
                    return (
                      <Row
                        key={display.id}
                        state={state}
                        title={display.title}
                        about={words}
                        actions={
                          <>
                            <Choice
                              className={styles.screen}
                              aria-label={`Screen of ${display.title}`}
                              value={known.set.get(display.id) ?? ""}
                              options={options}
                              onChange={(event) => act(choose(display.id, event.target.value))}
                            />
                            {display.paired ? (
                              <Button
                                aria-label={`Send away ${display.title}`}
                                onClick={() => sendAway(`/api/displays/${display.id}/key`, display.title)}
                              >
                                Send away
                              </Button>
                            ) : (
                              <Button
                                aria-label={`Let in again ${display.title}`}
                                onClick={() => setLetting(display.id)}
                              >
                                Let in again
                              </Button>
                            )}
                          </>
                        }
                      />
                    );
                  })}
                </Rows>
              </section>
            )}
            {remotes.length > 0 && (
              <section>
                <h2>Remotes</h2>
                <Rows label="Remotes">
                  {remotes.map((remote) => (
                    <Row
                      key={remote.id}
                      title={remote.title}
                      about="Changes what the displays show"
                      actions={
                        <Button
                          aria-label={`Send away ${remote.title}`}
                          onClick={() => sendAway(`/api/remotes/${remote.id}`, remote.title)}
                        >
                          Send away
                        </Button>
                      }
                    />
                  ))}
                </Rows>
              </section>
            )}
            <p className={styles.about}>
              {others
                ? "Other devices on your network can open the page of a display. It shows them a code and nothing else until you let them in. The studio opens on this PC only. What goes over the network isn't encrypted."
                : "Only this PC can open the page of a display."}{" "}
              The address of a display that is let in has its key: whoever has the address has the key. Letting it in
              again gives it another one.
            </p>
          </Parts>
        )}
      </Layout>
      {letting && (
        <LetIn
          displays={displays}
          others={others}
          which={letting === true ? undefined : letting}
          onClose={() => setLetting(undefined)}
          onDone={(what) => {
            setLetting(undefined);
            say(what);
            void look();
          }}
        />
      )}
    </>
  );
}

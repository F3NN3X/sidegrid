import { useCallback, useState } from "react";
import type {
  WireAgentAnswer,
  WireAgentFile,
  WireAgentLimits,
  WireAgents,
  WireSwitchAgentLimits,
  WireSwitchAgents,
} from "../../formats/types.ts";
import { Button, Buttons } from "../../ui/button.tsx";
import { Note } from "../../ui/note.tsx";
import { Parts } from "../../ui/parts.tsx";
import { useEvery } from "../frame/every.ts";
import { Waiting } from "../frame/waiting.tsx";
import { ask, send, whyNot } from "../server.ts";
import styles from "./agents.module.css";
import part from "./part.module.css";

const EVERY = 5000;
const ANSWERS: Record<WireAgentAnswer["answer"], string> = {
  allow: "Allowed",
  deny: "Denied",
  none: "Nobody answered",
  gone: "The agent didn't wait for it",
};

function wordsOf(file: WireAgentFile, on: boolean): string {
  switch (file.state) {
    case "missing":
      return "It isn't on this PC.";
    case "closed":
      return "Nothing is written in it.";
    case "without":
      return on ? "These lines are not in it." : "These lines would be added. Nothing else in it changes.";
    case "with":
      return "These lines are in it.";
    case "other":
      return "Lines of Sidegrid are in it.";
  }
}

function File({ file, on }: { file: WireAgentFile; on: boolean }) {
  return (
    <article className={part.card}>
      <h3>{file.title}</h3>
      <p>
        {wordsOf(file, on)} {file.say}
      </p>
      {file.lines.length > 0 && (
        // What would be written is seen without asking for it.
        <details className={styles.file} open={file.state !== "with"}>
          <summary>{file.file}</summary>
          <dl className={styles.lines}>
            {file.lines.map((line) => (
              <div key={line.name}>
                <dt>{line.name}</dt>
                <dd>
                  <code>{line.text}</code>
                </dd>
              </div>
            ))}
          </dl>
        </details>
      )}
    </article>
  );
}

/** Asking for Claude's limits directly: what is read for that is said before it is switched on. */
function Limits(props: { limits: WireAgentLimits; busy: boolean; turn: (on: boolean) => void }) {
  const { on, file, say } = props.limits;
  if (!file) return null;
  return (
    <article className={part.card}>
      <h3>Claude's limits when you don't use it here</h3>
      <p>
        Claude Code only tells your limits while you use it on this PC. Sidegrid can ask Anthropic for them itself. For
        that it reads <code>{file}</code>, where Claude Code keeps its login, and uses that login to ask
        api.anthropic.com for your limits: at most every 5 minutes, and only while a screen or an alert uses them. The
        login is never copied, saved or logged, and goes nowhere else. Sidegrid doesn't renew it either: when it has run
        out, use Claude Code once.
      </p>
      <div>
        <Button disabled={props.busy} onClick={() => props.turn(!on)}>
          {on ? "Stop asking for Claude's limits" : "Read the login and ask for Claude's limits"}
        </Button>
      </div>
      {on && say && <p>{say}</p>}
    </article>
  );
}

function Answers({ answers }: { answers: WireAgentAnswer[] }) {
  if (answers.length === 0) return null;
  return (
    <details className={part.card}>
      <summary>Answered on a display</summary>
      <table className={styles.answers}>
        <tbody>
          {answers.map((one) => (
            <tr key={`${one.at} ${one.agent} ${one.tool}`}>
              <td>{new Date(one.at).toLocaleString()}</td>
              <td>{ANSWERS[one.answer]}</td>
              <td>{one.tool}</td>
              <td>{one.project}</td>
              <td>{one.display}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </details>
  );
}

/** The coding agents: what is written into their settings, shown before it is, and taking it out again. */
export function Agents() {
  const [known, setKnown] = useState<WireAgents>();
  const [said, setSaid] = useState("");
  const [busy, setBusy] = useState(false);

  const look = useCallback(async (withLines?: true) => {
    try {
      const answer = await ask(withLines ? "/api/agents?lines=1" : "/api/agents");
      if (!answer.ok) return;
      const now = (await answer.json()) as WireAgents;
      // While it is off the settings are only read when somebody asks for that, and what was read then stays.
      setKnown((before) => (now.files || now.on || before?.on ? now : { ...before, ...now }));
    } catch {
      // It is asked for again soon.
    }
  }, []);

  useEvery(EVERY, look);

  const put = async (path: string, body: WireSwitchAgents | WireSwitchAgentLimits) => {
    setBusy(true);
    try {
      const answer = await send("PUT", path, body);
      setSaid(answer.ok ? "" : await whyNot(answer));
      // It says why a file couldn't be changed, which the next look doesn't.
      if (answer.ok) setKnown((await answer.json()) as WireAgents);
      else await look(true);
    } catch {
      setSaid("The server doesn't answer.");
    }
    setBusy(false);
  };

  const turn = (body: WireSwitchAgents) => put("/api/agents", body);

  if (!known) return <Waiting />;
  const { on, seen, files = [] } = known;
  const is = (...states: WireAgentFile["state"][]) => files.some((file) => states.includes(file.state));
  const hasCodex = files.some((file) => file.agent === "codex" && file.state === "with");
  return (
    <section aria-label="Coding agents">
      <Parts>
        <section>
          <h2>Coding agents</h2>
          <p className={part.lead}>
            What Claude Code and Codex are doing, their limits and their tokens. For that they start a small program of
            Sidegrid when something happens, and lines in their settings tell them to. You see those before they are
            written. Sidegrid keeps the names of the agent, the project and the tool, times and numbers. It never keeps
            what you or they write.
          </p>
          <Buttons>
            {!known.files && <Button onClick={() => look(true)}>Show the lines</Button>}
            {!on && is("without") && (
              <Button kind="main" disabled={busy} onClick={() => turn({ on: true, seen })}>
                Write these lines and switch on
              </Button>
            )}
            {on && is("without", "other") && (
              <Button kind="main" disabled={busy} onClick={() => turn({ on: true, seen })}>
                Write the lines again
              </Button>
            )}
            {(on || is("other")) && (
              <Button disabled={busy} onClick={() => turn({ on: false })}>
                {on ? "Switch off and take the lines out" : "Take the lines out"}
              </Button>
            )}
          </Buttons>
        </section>
        {said && <Note kind="alert">{said}</Note>}
        {on && (
          <Note>
            <p>An agent that runs already may only notice when it is started again.</p>
            {hasCodex && <p>Codex doesn't start the program before you say so once: type /hooks in it.</p>}
          </Note>
        )}
        {files.map((file) => (
          <File key={file.agent} file={file} on={on} />
        ))}
        {on && (
          <Limits limits={known.limits} busy={busy} turn={(limits) => put("/api/agents/limits", { on: limits })} />
        )}
        <Answers answers={known.answers} />
      </Parts>
    </section>
  );
}

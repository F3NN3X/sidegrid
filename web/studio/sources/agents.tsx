import { useCallback, useState } from "react";
import type {
  WireAgentAnswer,
  WireAgentFile,
  WireAgentLine,
  WireAgents,
  WireAgentsLimits,
  WireSwitchAgentLimits,
  WireSwitchAgents,
} from "../../formats/types.ts";
import { Button, Buttons } from "../../ui/button.tsx";
import { Note } from "../../ui/note.tsx";
import { Parts } from "../../ui/parts.tsx";
import { useWhen } from "../draw/when.ts";
import { useEvery } from "../frame/every.ts";
import { Waiting } from "../frame/waiting.tsx";
import { ask, send, whyNot } from "../server.ts";
import styles from "./agents.module.css";
import part from "./part.module.css";

const EVERY = 5000;
const ANSWERS: Record<WireAgentAnswer["answer"], string> = {
  allow: "Allowed",
  deny: "Denied",
  none: "No response",
  gone: "Request expired",
};

function wordsOf(file: WireAgentFile, on: boolean): string {
  if (file.old)
    return file.state === "with"
      ? "Both InfoPanel Studio and Sidegrid have entries here."
      : file.state === "other"
        ? "InfoPanel Studio entries found. Sidegrid entries are out of date."
        : `InfoPanel Studio has lines in it${on ? ", and ours are not." : "."}`;
  switch (file.state) {
    case "missing":
      return "Not installed on this PC.";
    case "closed":
      // What it says tells why, and lines of ours can be in it.
      return "";
    case "without":
      return on ? "These lines are not in it." : "Only the following lines will be added.";
    case "with":
      return "These lines are in it.";
    case "other":
      return "Sidegrid entries found.";
  }
}

const Lines = ({ lines }: { lines: WireAgentLine[] }) => (
  <dl className={styles.lines}>
    {lines.map((line) => (
      <div key={`${line.name} ${line.text}`}>
        <dt>{line.name}</dt>
        <dd>
          <code>{line.text}</code>
        </dd>
      </div>
    ))}
  </dl>
);

/** What taking over from InfoPanel Studio does in a file: what goes and what comes, before it is done. */
function Old({ file }: { file: WireAgentFile }) {
  if (!file.old) return null;
  const { goes, comes, own } = file.old;
  return (
    <>
      <code>{file.file}</code>
      {own && (
        <p>
          Your own line below the prompt goes on as it is: <code>{own}</code>
        </p>
      )}
      <div className={styles.both}>
        <section aria-label="Lines to remove">
          <h4>Remove these InfoPanel Studio entries</h4>
          <Lines lines={goes} />
        </section>
        <section aria-label="Lines to add">
          <h4>Add these entries</h4>
          <Lines lines={comes} />
        </section>
      </div>
    </>
  );
}

/** Where the copy is from before InfoPanel Studio's lines went, and the way back. */
function Back({ file, on }: { file: WireAgentFile; on: boolean }) {
  if (!file.copy) return null;
  const { gone } = file.copy;
  return (
    <details className={styles.file}>
      <summary>{gone ? "Original file" : "Going back to InfoPanel Studio"}</summary>
      {gone ? (
        <p>
          InfoPanel Studio isn't on this PC any more, so its lines would do nothing. The file as it was with them is
          kept, and only you can open it:
        </p>
      ) : (
        <>
          <ol className={styles.steps}>
            {on && (
              <li>
                Press <b>Disable and remove entries</b> here.
              </li>
            )}
            <li>
              In the settings of InfoPanel Studio, switch <b>Connect coding agents</b> off and on again. It writes its
              lines anew.
            </li>
          </ol>
          <p>The file as it was before is kept too, and only you can open it:</p>
        </>
      )}
      <p>
        <code>{file.copy.file}</code>
      </p>
      <p>
        To use that, close {file.title}, name a copy of it <b>{file.file?.split("\\").pop()}</b>, and put that in the
        place of <code>{file.file}</code>. What was changed there since then is lost.
      </p>
    </details>
  );
}

/** InfoPanel Studio has its lines in the settings: what can be done about it. Nothing is done without a press. */
function TakeOver(props: { files: WireAgentFile[]; on: boolean; busy: boolean; turn: (instead: boolean) => void }) {
  const { files, on, busy, turn } = props;
  const olds = files.filter((file) => file.old);
  if (olds.length === 0) return null;
  const isGone = olds.every((file) => file.old?.gone);
  const hasLine = olds.some((file) => file.old?.goes.some(({ name }) => name === "statusLine.command"));
  return (
    <section
      className={part.card}
      aria-label="Replace InfoPanel Studio entries"
      data-help="coding-agents/replace-infopanel-studio-entries"
    >
      <h3>
        {isGone ? "InfoPanel Studio was removed but its entries remain" : "InfoPanel Studio receives agent activity"}
      </h3>
      <p>
        {isGone
          ? "Your agents still try to launch a missing InfoPanel Studio program. "
          : "Its lines are in the settings of your agents. "}
        Sidegrid can take over: the lines of InfoPanel Studio (its last version, 1.4, was already called Sidegrid) are
        taken out, and ours are written in their place. You see both below. Nothing else in the files changes, and a
        copy of each is kept first, which only you can open.
      </p>
      {!isGone && (
        <p>
          <b>InfoPanel Studio will stop receiving agent events.</b> If you go on using it, switch{" "}
          <b>Connect coding agents</b> off in its settings too, or it may write its lines again after an update.
        </p>
      )}
      <Buttons>
        <Button kind="main" disabled={busy} onClick={() => turn(true)}>
          Replace InfoPanel Studio entries
        </Button>
      </Buttons>
      {!on && !isGone && (
        <details className={styles.file}>
          <summary>Keep InfoPanel Studio entries</summary>
          <p>
            Then both hear your agents. What is under “Add these entries” is written beside the lines of InfoPanel
            Studio
            {hasLine ? (
              <>
                , but not <code>statusLine.command</code>: the line below Claude Code's prompt stays with InfoPanel
                Studio, so limits, cost and how full a session is are not known here.
              </>
            ) : (
              "."
            )}
          </p>
          <Button disabled={busy} onClick={() => turn(false)}>
            Add alongside InfoPanel Studio
          </Button>
        </details>
      )}
    </section>
  );
}

function File({ file, on }: { file: WireAgentFile; on: boolean }) {
  return (
    <article className={part.card}>
      <h3>{file.title}</h3>
      <p>
        {wordsOf(file, on)} {file.say}
      </p>
      <Old file={file} />
      {!file.old && file.lines.length > 0 && (
        // What would be written is seen without asking for it.
        <details className={styles.file} open={file.state !== "with"}>
          <summary>{file.file}</summary>
          <Lines lines={file.lines} />
        </details>
      )}
      <Back file={file} on={on} />
    </article>
  );
}

/** Asking for Claude's limits directly: what is read for that is said before it is switched on. */
function Limits(props: { limits: WireAgentsLimits; busy: boolean; turn: (on: boolean) => void }) {
  const { on, file, say } = props.limits;
  if (!file) return null;
  return (
    <article className={part.card}>
      <h3>Check Claude usage limits when idle</h3>
      <p>
        Claude Code only tells your limits while you use it on this PC. Sidegrid can ask Anthropic for them itself. For
        that it reads <code>{file}</code>, where Claude Code keeps its login, and uses that login to ask
        api.anthropic.com for your limits: at most every 5 minutes, and only while a screen or an alert uses them. The
        login is never copied, saved or logged, and goes nowhere else. Sidegrid doesn't renew it either: when it has run
        out, use Claude Code once.
      </p>
      <div>
        <Button disabled={props.busy} onClick={() => props.turn(!on)}>
          {on ? "Stop checking Claude limits" : "Use Claude Code credentials to check limits"}
        </Button>
      </div>
      {on && say && <p>{say}</p>}
    </article>
  );
}

/** The same for Codex, which is started for it and keeps its login to itself. */
function CodexLimits(props: { limits: WireAgentsLimits; busy: boolean; turn: (on: boolean) => void }) {
  const { on, file, say } = props.limits;
  if (!file && !on) return null;
  return (
    <article className={part.card}>
      <h3>Check Codex usage limits when idle</h3>
      <p>
        Codex only writes your limits down while you use it on this PC, so they can be old. Sidegrid can ask Codex for
        them. For that it starts {file ? <code>{file}</code> : "Codex"} without a window, asks it for your limits and
        nothing else, and ends it: at most every 5 minutes, and only while a screen or an alert uses them. Codex asks
        OpenAI with its own login, and may renew that as it always does. Sidegrid never sees the login. When there is no
        answer, the numbers of your last session stay, and a card says how old they are.
      </p>
      <div>
        <Button disabled={props.busy} onClick={() => props.turn(!on)}>
          {on ? "Stop checking Codex limits" : "Start Codex to check limits"}
        </Button>
      </div>
      {on && say && <p>{say}</p>}
    </article>
  );
}

function Answers({ answers }: { answers: WireAgentAnswer[] }) {
  const when = useWhen();
  if (answers.length === 0) return null;
  return (
    <details className={part.card}>
      <summary>Answered on a display</summary>
      <table className={styles.answers}>
        <tbody>
          {answers.map((one) => (
            <tr key={`${one.at} ${one.agent} ${one.tool}`}>
              <td>{when(one.at, "second")}</td>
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
      setKnown((before) => {
        if (now.files || now.on || !before?.files || before.on) return now;
        return { ...now, files: before.files, ...(before.seen !== undefined && { seen: before.seen }) };
      });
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
      setSaid("Server not responding. Check that Sidegrid is running.");
    }
    setBusy(false);
  };

  const turn = (body: WireSwitchAgents) => put("/api/agents", body);

  if (!known) return <Waiting />;
  const { on, seen, files = [] } = known;
  const is = (...states: WireAgentFile["state"][]) => files.some((file) => states.includes(file.state));
  const hasOld = files.some((file) => file.old);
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
            {!known.files && <Button onClick={() => look(true)}>Preview changes</Button>}
            {!on && !hasOld && is("without") && (
              <Button kind="main" disabled={busy} onClick={() => turn({ on: true, seen })}>
                Apply changes and enable
              </Button>
            )}
            {on && is("without", "other") && (
              <Button kind={hasOld ? "plain" : "main"} disabled={busy} onClick={() => turn({ on: true, seen })}>
                Reapply changes
              </Button>
            )}
            {(on || is("other")) && (
              <Button disabled={busy} onClick={() => turn({ on: false })}>
                {on ? "Disable and remove entries" : "Remove entries"}
              </Button>
            )}
          </Buttons>
        </section>
        {said && <Note kind="alert">{said}</Note>}
        <TakeOver files={files} on={on} busy={busy} turn={(instead) => turn({ on: true, seen, instead })} />
        {on && (
          <Note>
            <p>Restart running agents to apply changes.</p>
            {hasCodex && <p>In Codex, run /hooks to approve Sidegrid once.</p>}
          </Note>
        )}
        {files.map((file) => (
          <File key={file.agent} file={file} on={on} />
        ))}
        {on && (
          <Limits limits={known.limits} busy={busy} turn={(limits) => put("/api/agents/limits", { on: limits })} />
        )}
        {on && (
          <CodexLimits
            limits={known.codex}
            busy={busy}
            turn={(limits) => put("/api/agents/limits", { on: limits, agent: "codex", file: known.codex.file })}
          />
        )}
        <Answers answers={known.answers} />
        {known.copies && (
          <Note>
            <p>
              Before Sidegrid changes a settings file it keeps a copy, which can have keys in it, such as those under{" "}
              <code>env</code>. The copies stay when you switch this off. You can delete them: they are in{" "}
              <code>{known.copies}</code>
            </p>
          </Note>
        )}
      </Parts>
    </section>
  );
}

// Safety's part about programs: which ones a key may start, and what was started.
import { useRef, useState } from "react";
import type { Program, WireStart } from "../../../formats/types.ts";
import { Ask } from "../../../ui/ask.tsx";
import { Button } from "../../../ui/button.tsx";
import { Note } from "../../../ui/note.tsx";
import { Rows, Row as Thing } from "../../../ui/rows.tsx";
import { useAround } from "../../draw/around.ts";
import { useFile } from "../../files/use.ts";
import { say } from "../../frame/messages.tsx";
import { Exact } from "../../pick/program/exact.tsx";
import { ProgramForm } from "../../pick/program/form.tsx";
import { AWAY, useStarts } from "../../pick/program/known.ts";
import { calledBy, PROGRAM, START, usesOf, without } from "../../pick/program/list.ts";
import { send, whyNot } from "../../server.ts";
import { Part } from "../part.tsx";
import type { Row } from "../rows.ts";
import styles from "./programs.module.css";

const AND = new Intl.ListFormat("en", { type: "conjunction" });

export function Allowed({ row }: { row: Row }) {
  const { doc } = useFile("settings");
  const { approved = [] } = doc?.safety ?? {};
  const starts = useStarts(false, approved);
  const [isAdding, setAdding] = useState(false);
  return (
    <Part row={row}>
      {approved.length > 0 && (
        <Rows label={row.title}>
          {approved.map((own) => (
            <One key={own.id} own={own} lack={starts?.lacks[own.id]} />
          ))}
        </Rows>
      )}
      <Button icon="plus" onClick={() => setAdding(true)}>
        Allow a program
      </Button>
      {isAdding && <ProgramForm onAllowed={() => setAdding(false)} onClose={() => setAdding(false)} />}
    </Part>
  );
}

function One({ own, lack }: { own: Program; lack?: string }) {
  const { file, doc } = useFile("settings");
  const around = useAround();
  const [doing, setDoing] = useState<"change" | "remove">();
  const [why, setWhy] = useState<string>();
  const byRemove = useRef<HTMLButtonElement>(null);
  const uses = around && usesOf(own.id, around, doc?.games?.own);
  const start = async () => {
    setWhy(undefined);
    try {
      const answer = await send("POST", "/api/do", { do: START, with: { [PROGRAM]: own.id } });
      if (answer.ok) say(`${own.title} is started.`);
      else setWhy(await whyNot(answer));
    } catch {
      setWhy(AWAY);
    }
  };
  return (
    <Thing
      title={own.title}
      tip={own.title}
      about={uses && (uses.length > 0 ? `On ${AND.format(uses)}` : "On no key")}
      actions={
        <>
          <Button aria-label={`Start ${own.title} now`} onClick={() => void start()}>
            Start it now
          </Button>
          <Button kind="bare" icon="edit" tip={`Change ${own.title}`} onClick={() => setDoing("change")} />
          <Button
            ref={byRemove}
            kind="bare"
            icon="trash"
            aria-label={`Remove ${own.title}`}
            tip={doing === "remove" ? undefined : "Remove"}
            onClick={() => setDoing("remove")}
          />
        </>
      }
    >
      <Exact run={own.run} with={own.with} />
      {lack && <Note>{lack}</Note>}
      {why && <Note kind="alert">{why}</Note>}
      {doing === "remove" && (
        <Ask
          by={byRemove}
          yes="Remove"
          onNo={() => setDoing(undefined)}
          onYes={() => {
            setDoing(undefined);
            file.change(without(own.id));
          }}
        >
          <p>
            {uses && uses.length > 0
              ? `No key starts ${own.title} any more then. These do nothing: on ${AND.format(uses)}.`
              : `No key can start ${own.title} then, and none does now.`}
          </p>
        </Ask>
      )}
      {doing === "change" && (
        <ProgramForm own={own} onAllowed={() => setDoing(undefined)} onClose={() => setDoing(undefined)} />
      )}
    </Thing>
  );
}

const when = new Intl.DateTimeFormat(undefined, { dateStyle: "medium", timeStyle: "medium" });

const CAME: Record<WireStart["came"], string> = {
  started: "Started",
  handed: "Handed to Windows",
  tried: "Only written down",
  failed: "Not started",
  off: "Not started: it was switched off",
  unknown: "Not started: it isn't allowed",
};

export function Started({ row }: { row: Row }) {
  const starts = useStarts(true)?.starts;
  return (
    <Part row={row}>
      {starts?.length === 0 && <p>Nothing yet.</p>}
      {starts && starts.length > 0 && (
        // biome-ignore lint/a11y/noNoninteractiveTabindex: it is scrolled with the keys.
        <section className={styles.log} tabIndex={0} aria-label={row.title}>
          <table>
            <tbody>
              {starts.map(({ at, program, title, display, came, say: more }) => (
                <tr key={`${at} ${program} ${came} ${display}`}>
                  <td>{when.format(at)}</td>
                  <td>
                    <b>{title ?? calledBy(program)}</b>
                    <span>
                      {CAME[came]}
                      {more && `. ${more}`}
                    </span>
                  </td>
                  <td>{display ?? "On this PC"}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </section>
      )}
    </Part>
  );
}

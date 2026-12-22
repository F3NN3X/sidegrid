// The report for whoever helps: seen whole first, and what is seen is what is copied or saved. Nothing sends it.
import { useState } from "react";
import { version } from "../../../package.json";
import type { WireReport } from "../../formats/types.ts";
import { Button, Buttons } from "../../ui/button.tsx";
import { Note } from "../../ui/note.tsx";
import { say } from "../frame/messages.tsx";
import { saveAs } from "../frame/save-as.ts";
import { ask, whyNot } from "../server.ts";
import { Part, Plain } from "./part.tsx";
import type { Row } from "./rows.ts";

interface Agent {
  getHighEntropyValues: (of: string[]) => Promise<{
    platform?: string;
    platformVersion?: string;
    fullVersionList?: { brand: string; version: string }[];
  }>;
}

/** Windows says 13 and more for Windows 11, and less for 10. */
async function system(): Promise<string[]> {
  const agent = (navigator as { userAgentData?: Agent }).userAgentData;
  const told = await agent?.getHighEntropyValues(["platformVersion", "fullVersionList"]).catch(() => undefined);
  const { platform = "Unknown system", platformVersion = "", fullVersionList = [] } = told ?? {};
  const windows = Number.parseInt(platformVersion, 10) >= 13 ? "Windows 11" : "Windows 10";
  const engine = fullVersionList.find(({ brand }) => brand === "Chromium")?.version;
  const name = platform === "Windows" ? windows : platform;
  return [`System: ${name}${platformVersion && ` (${platformVersion})`}`, `Web engine: ${engine ?? "unknown"}`];
}

/** What the server says of itself is made there, out of a list of what may be in it (http/report/). */
async function ofServer(): Promise<string> {
  try {
    const answer = await ask("/api/report");
    return answer.ok ? ((await answer.json()) as WireReport).text : `Server: ${await whyNot(answer)}`;
  } catch {
    return "Server: it doesn't answer, so nothing more is known.";
  }
}

const made = async () => [`Sidegrid: ${version}`, ...(await system()), await ofServer()].join("\n");

export function Report({ row }: { row: Row }) {
  const [text, setText] = useState<string>();
  const [isBusy, setBusy] = useState(false);
  const [isStuck, setStuck] = useState(false);
  const make = async () => {
    setBusy(true);
    setStuck(false);
    setText(await made());
    setBusy(false);
  };
  const copy = async (text: string) => {
    try {
      await navigator.clipboard.writeText(text);
      setStuck(false);
      say("The report is copied, as you see it here.");
    } catch {
      setStuck(true);
    }
  };
  const save = (text: string) => {
    saveAs("sidegrid-report.txt", new Blob([text], { type: "text/plain" }));
    say("sidegrid-report.txt is saved, with your downloads.");
  };
  return (
    <Part row={row}>
      <Buttons>
        <Button disabled={isBusy} onClick={make}>
          {text === undefined ? "Make the report" : "Make it again"}
        </Button>
        {text !== undefined && (
          <>
            <Button icon="copy" disabled={isBusy} onClick={() => copy(text)}>
              Copy
            </Button>
            <Button icon="download" disabled={isBusy} onClick={() => save(text)}>
              Save
            </Button>
          </>
        )}
      </Buttons>
      {isStuck && <Note kind="alert">Windows doesn't let it be copied. Mark the text and press Ctrl+C.</Note>}
      {text !== undefined && <Plain label="The report" text={text} size="whole" />}
    </Part>
  );
}

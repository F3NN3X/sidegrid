// Safety's part about web pages that keep the user signed in: which sites may, and the way out of all of them.
import { useRef, useState } from "react";
import { Ask } from "../../../ui/ask.tsx";
import { Button } from "../../../ui/button.tsx";
import { Note } from "../../../ui/note.tsx";
import { Rows, Row as Thing } from "../../../ui/rows.tsx";
import { isListed, removed, siteOf, sitesIn } from "../../files/sites.ts";
import { useFile } from "../../files/use.ts";
import { clearSites, inApp } from "../../frame/app.ts";
import { say } from "../../frame/messages.tsx";
import { SignIn } from "../../frame/sign-in.tsx";
import { Part } from "../part.tsx";
import type { Row } from "../rows.ts";

export function Sites({ row }: { row: Row }) {
  const { doc } = useFile("settings");
  const sites = sitesIn(doc);
  return (
    <Part row={row}>
      {sites.length > 0 ? (
        <Rows label={row.title}>
          {sites.map((site) => (
            <One key={site} site={site} />
          ))}
        </Rows>
      ) : (
        doc && <Note>No sites yet. In Edit, turn on Show in Sidegrid's own browser on a Web page widget.</Note>
      )}
      {inApp && <Clear />}
    </Part>
  );
}

function One({ site }: { site: string }) {
  const { file, doc } = useFile("settings");
  const [isAsking, ask] = useState(false);
  const byRemove = useRef<HTMLButtonElement>(null);
  const isOpen = isListed(doc, siteOf(site) ?? site);
  return (
    <Thing
      title={site}
      tip={site}
      about={isOpen ? undefined : "Add it under Local web addresses too"}
      actions={
        <>
          {inApp && isOpen && <SignIn address={site} isBare />}
          <Button
            ref={byRemove}
            kind="bare"
            icon="trash"
            aria-label={`Remove ${site}`}
            tip={isAsking ? undefined : "Remove"}
            onClick={() => ask(true)}
          />
        </>
      }
    >
      {isAsking && (
        <Ask by={byRemove} yes="Remove" onNo={() => ask(false)} onYes={() => file.change(removed(site))}>
          <p>Displays stop keeping you signed in to {site}. To delete the sign-in too, use Sign out and clear.</p>
        </Ask>
      )}
    </Thing>
  );
}

function Clear() {
  const [is, setIs] = useState<"asks" | "clears">();
  const [why, setWhy] = useState<string>();
  const by = useRef<HTMLButtonElement>(null);
  const clear = async () => {
    setIs("clears");
    setWhy(undefined);
    try {
      await clearSites();
      say("Signed out of all sites.");
    } catch (error) {
      setWhy(String(error));
    }
    setIs(undefined);
  };
  return (
    <>
      <Button ref={by} disabled={is === "clears"} onClick={() => setIs("asks")}>
        {is === "clears" ? "Signing out…" : "Sign out and clear"}
      </Button>
      {is === "asks" && (
        <Ask by={by} yes="Sign out and clear" onNo={() => setIs(undefined)} onYes={clear}>
          <p>This signs you out of all these sites and deletes what they stored on this PC. The list stays.</p>
        </Ask>
      )}
      {why && <Note kind="alert">{why}</Note>}
    </>
  );
}

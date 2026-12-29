// The addresses that other programs can use, in one list. Each needs a key of its own: see docs/formats/guide-remotes.md.
import { useState } from "react";
import { Button } from "../../ui/button.tsx";
import { Note } from "../../ui/note.tsx";
import { Rows, Row as Shown } from "../../ui/rows.tsx";
import { say } from "../frame/messages.tsx";
import { forOthers, useNetwork } from "../frame/network.ts";
import { Link, Part } from "./part.tsx";
import type { Row } from "./rows.ts";

const GUIDE = "https://github.com/F3NN3X/sidegrid/blob/main/docs/formats/guide-remotes.md";

const ALL = [
  { path: "/api/pair", title: "Pair a program", does: "Ask for a code, then for a key." },
  { path: "/api/control", title: "Control displays", does: "Read what they show, and change it." },
  { path: "/api/control/live", title: "Live changes", does: "Hear of each change and value as it happens." },
  { path: "/api/control/live/{connection}/values", title: "Live values", does: "Choose which values to hear of." },
];

export function Addresses({ row }: { row: Row }) {
  const { now } = useNetwork();
  const [why, setWhy] = useState("");
  if (!now) return null;
  const here = `http://127.0.0.1:${now.port}`;
  const there = forOthers(now);
  const copy = async (address: string) => {
    try {
      await navigator.clipboard.writeText(address);
      say("Address copied.");
      setWhy("");
    } catch {
      setWhy(`Couldn't copy the address. It is ${address}`);
    }
  };
  return (
    <Part row={row}>
      <Rows label={row.title}>
        {ALL.map(({ path, title, does }) => (
          <Shown
            key={path}
            title={title}
            about={`${path} · ${does}`}
            actions={
              <Button onClick={() => copy(here + path)} aria-label={`Copy the address ${path}`}>
                Copy
              </Button>
            }
          />
        ))}
      </Rows>
      {why && <Note kind="alert">{why}</Note>}
      <small>
        They begin with {here} on this PC
        {there
          ? `, and with ${there.http}${there.https ? ` or ${there.https}` : ""} on other devices. `
          : ". Other devices can't connect now. "}
        <Link to={GUIDE}>How to use them</Link>
      </small>
    </Part>
  );
}

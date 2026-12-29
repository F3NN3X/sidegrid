// https for other devices: the switch, and the certificate that each of them needs.
import { useEffect, useRef, useState } from "react";
import type { WireCertificate, WireSecure } from "../../formats/types.ts";
import { Ask } from "../../ui/ask.tsx";
import { Button, Buttons } from "../../ui/button.tsx";
import { Note } from "../../ui/note.tsx";
import { Switch } from "../../ui/switch.tsx";
import { useWhen } from "../draw/when.ts";
import { Line } from "../form/line.tsx";
import { openHelpWindow } from "../frame/app.ts";
import { useDisplays } from "../frame/displays.ts";
import { say } from "../frame/messages.tsx";
import { forOthers, read as readNetwork, useNetwork } from "../frame/network.ts";
import { saveAs } from "../frame/save-as.ts";
import { ask, onServer, send, whyNot } from "../server.ts";
import type { Row } from "./rows.ts";
import styles from "./secure.module.css";

/** Characters of the fingerprint that are to be compared: 64 bits, which nobody makes a second certificate for. */
const COMPARED = 16;
const NOT_THERE = "Server not responding. Nothing changed. Try again.";

/** Two characters each, as devices write it. */
const inPairs = (hex: string) => (hex.toUpperCase().match(/../g) ?? []).join(":");

/** How it is, and what changes it. `others` is another word each time the addresses may be others. */
function useSecure(others: unknown) {
  const [state, setState] = useState<WireSecure>();
  const [isBusy, setBusy] = useState(false);
  const [why, setWhy] = useState<string>();
  // biome-ignore lint/correctness/useExhaustiveDependencies: it is asked again for each.
  useEffect(
    () =>
      onServer(async () => {
        const answer = await ask("/api/secure").catch(() => undefined);
        if (answer?.ok) setState((await answer.json()) as WireSecure);
      }),
    [others],
  );
  const change = async (work: () => Promise<Response>, done?: string) => {
    setBusy(true);
    setWhy(undefined);
    try {
      const answer = await work();
      if (answer.ok) {
        setState((await answer.json()) as WireSecure);
        void readNetwork();
        if (done) say(done);
      } else setWhy(await whyNot(answer));
    } catch {
      setWhy(NOT_THERE);
    }
    setBusy(false);
  };
  return { state, isBusy, why, change };
}

/** Why a name is in no certificate. */
const NEVER: Record<NonNullable<WireSecure["never"]>[number]["why"], string> = {
  word: "a certificate for one word could also be good for addresses on the internet. Use the .local name or the number of this PC.",
  shared: "many people have addresses that end in this.",
  address:
    "this is an address and not a hostname. The addresses of your networks are in the certificate by themselves.",
  form: "this can't be a hostname.",
  many: "the certificate has no room for more names.",
};

type Asks = "off" | "make" | "remove";
const QUESTIONS: Record<Asks, { yes: string; text: string }> = {
  off: { yes: "Turn off", text: "" },
  make: {
    yes: "Make a new certificate",
    text: "Every device then needs the new certificate. Until it has it, open its display at the http:// address. Remove the old certificate from each device.",
  },
  remove: {
    yes: "Remove certificate",
    text: "The secure address stops working on every device. Remove the certificate from each device too. Help says how.",
  },
};

export function Secure({ row }: { row: Row }) {
  const { now } = useNetwork();
  const { state, isBusy, why, change } = useSecure(now);
  const displays = useDisplays();
  const [asks, setAsks] = useState<Asks>();
  const by = useRef<HTMLElement>(null);
  const uses = Array.isArray(displays) ? displays.filter(({ secure }) => secure).length : 0;
  const { on = false, certificate } = state ?? {};
  const put = (on: boolean) => void change(() => send("PUT", "/api/secure", { on }));
  const yes = () => {
    setAsks(undefined);
    if (asks === "off") put(false);
    if (asks === "make") void change(() => ask("/api/secure", { method: "POST" }), "New certificate made.");
    if (asks === "remove") void change(() => ask("/api/secure", { method: "DELETE" }), "Certificate removed.");
  };
  const wonder = (what: Asks) => (event: { currentTarget: HTMLElement }) => {
    by.current = event.currentTarget;
    setAsks(what);
  };
  const count = uses === 1 ? "1 display uses" : `${uses} displays use`;
  return (
    <>
      <Line label={row.title} hint={row.hint}>
        <Switch
          checked={on}
          disabled={!state || isBusy || (!on && !now?.others)}
          onChange={(event) => {
            const { checked } = event.target;
            if (checked || uses === 0) return put(checked);
            wonder("off")(event);
          }}
        />
      </Line>
      {!on && now && !now.others && <small>Turn on Let other devices connect first.</small>}
      {why && <Note kind="alert">{why}</Note>}
      {on && state?.why && <Note kind="alert">{state.why}</Note>}
      {on && certificate && <Certificate certificate={certificate} page={forOthers(now)?.http} works={state?.works} />}
      {on && state?.leftOut && (
        <Note kind="status">
          The certificate isn't good for {state.leftOut.join(", ")}: it was made before this PC had that. A device that
          opens Sidegrid there can only use http. Make a new certificate to include it.
        </Note>
      )}
      {on && state?.never && (
        <Note kind="status">
          <p>These hostnames can't be in a certificate, so the secure address doesn't work with them:</p>
          <ul className={styles.never}>
            {state.never.map(({ name, why }) => (
              <li key={name}>
                <b>{name}</b>: {NEVER[why]}
              </li>
            ))}
          </ul>
        </Note>
      )}
      {asks ? (
        <Ask by={by} yes={QUESTIONS[asks].yes} busy={isBusy} onYes={yes} onNo={() => setAsks(undefined)}>
          {asks === "off"
            ? `${count} the secure address now and will go blank. Open each again at its http:// address.`
            : QUESTIONS[asks].text}
        </Ask>
      ) : (
        certificate && (
          <Buttons>
            {on && (
              <Button disabled={isBusy} onClick={wonder("make")}>
                Make a new certificate…
              </Button>
            )}
            <Button disabled={isBusy} onClick={wonder("remove")}>
              Remove certificate…
            </Button>
          </Buttons>
        )
      )}
    </>
  );
}

interface CertificateProps {
  certificate: WireCertificate;
  /** Where other devices find this PC. */
  page: string | undefined;
  works: boolean | undefined;
}

function Certificate({ certificate, page, works }: CertificateProps) {
  const when = useWhen();
  const [why, setWhy] = useState<string>();
  const { fingerprint, until, ends, names, networks } = certificate;
  const day = when(until, "day") ?? until;
  const save = async () => {
    setWhy(undefined);
    const answer = await ask("/certificate.crt").catch(() => undefined);
    if (!answer?.ok) return setWhy("Couldn't save the certificate. Try again.");
    saveAs("sidegrid-certificate.crt", await answer.blob());
    say("Saved sidegrid-certificate.crt to Downloads.");
  };
  return (
    <>
      <div className={styles.certificate}>
        <p>
          Save the certificate, take the file to each device by cable, AirDrop, memory stick or your own email, and
          install it there. Displays then go to the secure address by themselves.
        </p>
        <Buttons>
          <Button kind="main" icon="download" disabled={!works} onClick={save}>
            Save certificate file
          </Button>
          <Button onClick={() => void openHelpWindow("displays/a-secure-connection")}>How to install it</Button>
        </Buttons>
        {why && <Note kind="alert">{why}</Note>}
        <p>Fingerprint (SHA-256). A device has to show the same:</p>
        <code className={styles.fingerprint} data-copy>
          <b>{inPairs(fingerprint.slice(0, COMPARED))}</b>
          <small>:{inPairs(fingerprint.slice(COMPARED))}</small>
        </code>
        <small>
          Good for {[...names, ...networks].join(", ")}, until {day}.
        </small>
      </div>
      {ends && (
        <Note kind="alert">The certificate runs out on {day}. Make a new one, and install it on each device.</Note>
      )}
      {works && page && (
        <Note>
          <p>
            A device can also get it at <code>{page}/certificate</code>. Somebody in your network could swap it on the
            way and then read all that this device does on the internet, also with your bank. So compare the {COMPARED}{" "}
            large characters above with those the device shows, and remove the certificate at once if they differ. If
            the device doesn't show this fingerprint, don't trust the certificate. Remove it and use the file from
            Studio. Windows doesn't show it.
          </p>
        </Note>
      )}
    </>
  );
}

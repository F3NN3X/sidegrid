import { type ReactNode, useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { addressOf, NO_ADDRESS, short } from "../studio/files/sensor-address.ts";
import fold from "../studio/form/fold.module.css";
import { openFolder } from "../studio/frame/app.ts";
import { ResetEverything } from "../studio/frame/reset-everything.tsx";
import { Line } from "../studio/frame/title-line.tsx";
import top from "../studio/frame/top.module.css";
import { UpdateRow } from "../studio/frame/update/row.tsx";
import { useUpdate } from "../studio/frame/update/state.ts";
import { Button, Buttons } from "../ui/button.tsx";
import { Field, Text } from "../ui/field.tsx";
import { Icon } from "../ui/icon.tsx";
import { Note } from "../ui/note.tsx";
import { NumberField } from "../ui/number.tsx";
import { Segments } from "../ui/segments.tsx";
import { again, lastSettings, log, movePort, type No, reset, saveAddress, state, type Told } from "./app.ts";
import styles from "./rescue.module.css";
import { wordsOf } from "./words.ts";

const FIRST = 1024;
const LAST = 65534;

/** What was asked for: `doing` until the app has tried it, and then what came of it. */
interface Asked {
  what: string;
  is: "doing" | "same" | "no";
  why?: string;
}

const windows = matchMedia("(prefers-color-scheme: light)");
const wear = (mode: Told["mode"]) => {
  const isLight = mode === "light" || (mode === "windows" && windows.matches);
  document.documentElement.dataset.look = isLight ? "light" : "dark";
};

export function Rescue() {
  const [told, setTold] = useState<Told>();
  const [asked, setAsked] = useState<Asked>();
  const first = useRef<HTMLButtonElement>(null);
  const isThere = told !== undefined;
  const look = useCallback(async () => {
    const now = await state().catch(() => undefined);
    if (!now) return;
    wear(now.mode);
    setTold(now);
  }, []);
  useEffect(() => {
    // Each time something was tried and is still wrong.
    const hear = async () => {
      await look();
      setAsked((before) => (before?.is === "doing" ? { ...before, is: "same" } : before));
    };
    look();
    window.addEventListener("sidegrid-rescue", hear);
    return () => window.removeEventListener("sidegrid-rescue", hear);
  }, [look]);
  useEffect(() => {
    if (isThere) first.current?.focus();
  }, [isThere]);

  if (!told)
    return (
      <Page>
        <p className={styles.dim}>Looking what is wrong…</p>
      </Page>
    );
  /** What is done is over when the app tells how it is then, or takes this window away. */
  const ask = async (what: string, does: () => Promise<No | undefined>) => {
    setAsked({ what, is: "doing" });
    const no = await does();
    if (no) setAsked({ what, is: "no", why: no.say });
  };
  const isBusy = asked?.is === "doing";
  const { title, what, helps } = wordsOf(told);
  const { kind, lost } = told;
  const isPort = kind === "port";
  // Windows itself has it, so another try helps least.
  const isKept = isPort && !told.program && told.say.startsWith("Windows");
  const port = <Port told={told} isMain={isKept} isBusy={isBusy} onPort={(to) => ask("port", () => movePort(to))} />;
  const settings = lost && (
    <Lost
      lost={lost}
      isBusy={isBusy}
      why={asked?.what === "settings" ? asked.why : undefined}
      onBack={() => ask("settings", lastSettings)}
    />
  );
  // Neither the program's file nor a window has anything to do with them.
  const areSettingsFirst = kind !== "missing" && kind !== "window";
  const theLog = <Log />;
  // What stops Sidegrid itself can be put right in a newer version.
  const isOfVersion = kind === "missing" || kind === "ends" || kind === "window";
  return (
    <Page>
      <header className={styles.head}>
        <span>
          <Icon name="alert" />
        </span>
        <h2>{title}</h2>
        <p>{what}</p>
        <p>{helps}</p>
      </header>
      <Buttons>
        <Button
          ref={first}
          kind={isKept ? "plain" : "main"}
          aria-disabled={isBusy}
          onClick={() => isBusy || ask("again", again)}
        >
          Try again
        </Button>
        {kind === "missing" && (
          <a className={styles.link} href="https://sidegrid.themely.dev" target="_blank" rel="noreferrer">
            Get Sidegrid again
          </a>
        )}
        <span className={styles.dim} role="status">
          {isBusy && "Trying…"}
          {asked?.is === "same" && "It was tried, and is as it was."}
        </span>
      </Buttons>
      {asked?.is === "no" && asked.what !== "settings" && asked.what !== "address" && (
        <Note kind="alert">{asked.why}</Note>
      )}
      {isPort && <div className={styles.card}>{port}</div>}
      {areSettingsFirst && settings}
      {(kind === "ends" || kind === "window") && <div className={styles.card}>{theLog}</div>}
      {isOfVersion && <Newer />}
      <p className={styles.dim}>Sidegrid opens by itself as soon as it can.</p>
      <More>
        {!isOfVersion && <Newer />}
        {!areSettingsFirst && settings}
        {!isPort && port}
        <Address
          address={told.address}
          isBusy={isBusy}
          why={asked?.what === "address" ? asked.why : undefined}
          onAddress={(to) => ask("address", () => saveAddress(to))}
        />
        {kind !== "ends" && kind !== "window" && theLog}
        <section className={styles.part}>
          <h3>Everything of yours</h3>
          <code data-copy>{told.folder}</code>
          <Button onClick={() => openFolder("data")}>Show the folder</Button>
        </section>
        <section className={styles.part}>
          <h3>Reset everything</h3>
          <small>Only when nothing else helps. What is there now goes into a backup first.</small>
          <ResetEverything reset={reset} />
        </section>
      </More>
    </Page>
  );
}

const Page = ({ children }: { children: ReactNode }) => (
  <div className={styles.window}>
    <Line>
      <div className={top.own}>
        <h1>What is wrong</h1>
      </div>
    </Line>
    <main className={styles.page}>
      <div className={styles.inner}>{children}</div>
    </main>
  </div>
);

/** Only for a copy that is updated. */
function Newer() {
  if (!useUpdate()?.installed) return null;
  return (
    <section className={styles.part}>
      <h3>A newer version</h3>
      <small>It can put right what is wrong here.</small>
      <UpdateRow label="A newer version" />
    </section>
  );
}

/** What doesn't help with this, but can be what somebody looks for. */
function More({ children }: { children: ReactNode }) {
  const [isOpen, setOpen] = useState(false);
  return (
    <details
      className={`${fold.fold} ${styles.more}`}
      onToggle={({ target, currentTarget }) => target === currentTarget && setOpen(currentTarget.open)}
    >
      <summary>
        <span>More</span>
        <Icon name="down" />
      </summary>
      {isOpen && <div className={styles.inside}>{children}</div>}
    </details>
  );
}

interface PortProps {
  told: Told;
  isMain: boolean;
  isBusy: boolean;
  onPort: (port: number) => void;
}

function Port({ told, isMain, isBusy, onPort }: PortProps) {
  const usual = told.free ?? told.port;
  const [typed, setTyped] = useState<number>();
  const port = typed ?? usual;
  return (
    <form
      className={styles.form}
      onSubmit={(event) => {
        event.preventDefault();
        if (!isBusy) onPort(Math.round(port));
      }}
    >
      <Field
        label={told.free ? "Another port. This one is free" : "Another port"}
        hint={
          <>
            Your displays then need the new address, and are let in again by their code. Bookmarks need it too.
            {told.lost?.good && " The last good settings are used with it."}
          </>
        }
      >
        <NumberField value={port} min={FIRST} max={LAST} onValue={(to) => setTyped(to)} />
        <Button type="submit" kind={isMain ? "main" : "plain"} disabled={isBusy}>
          Use this port
        </Button>
      </Field>
    </form>
  );
}

interface AddressProps {
  address: string | null;
  isBusy: boolean;
  why?: string;
  onAddress: (address: string | undefined) => void;
}

function Address({ address, isBusy, why, onAddress }: AddressProps) {
  const [typed, setTyped] = useState(address ? short(address) : "");
  const [isNone, setNone] = useState(false);
  const wrong = isNone ? NO_ADDRESS : why;
  return (
    <form
      className={styles.form}
      onSubmit={(event) => {
        event.preventDefault();
        const found = typed.trim() ? addressOf(typed) : undefined;
        setNone(typed.trim() !== "" && !found);
        if (!isBusy && (found || !typed.trim())) onAddress(found);
      }}
    >
      <Field
        label="Address of the sensor program"
        hint="Rust Panel or InfoPanel. Left empty, Sidegrid finds it on this PC by itself."
      >
        <Text
          value={typed}
          placeholder="Found by itself"
          maxLength={300}
          aria-invalid={wrong !== undefined}
          onChange={({ target }) => {
            setTyped(target.value);
            setNone(false);
          }}
        />
        <Button type="submit" disabled={isBusy}>
          Save and try again
        </Button>
      </Field>
      {wrong && (
        <small className={styles.wrong} role="alert">
          {wrong}
        </small>
      )}
    </form>
  );
}

const WHEN = new Intl.DateTimeFormat(undefined, { dateStyle: "long", timeStyle: "short" });

interface LostProps {
  lost: NonNullable<Told["lost"]>;
  isBusy: boolean;
  why?: string;
  onBack: () => void;
}

/** The settings can't be read. The last good ones are named before they are used, with their day. */
function Lost({ lost: { why, now, good }, isBusy, why: no, onBack }: LostProps) {
  return (
    <Note>
      <p>
        <b>Your settings couldn't be read</b>: {why.replace(/\.$/, "")}. They are kept in <code data-copy>{now}</code>.
      </p>
      {good ? (
        <p>
          The last good ones are from {WHEN.format(new Date(good.when))}, in <code data-copy>{good.file}</code>.
        </p>
      ) : (
        <p>There are no earlier ones, so everything is as usual.</p>
      )}
      {no && <p role="alert">{no}</p>}
      {good && (
        <Button disabled={isBusy} onClick={onBack}>
          Use the last good settings
        </Button>
      )}
    </Note>
  );
}

const LOGS = [
  { value: "server", title: "Server" },
  { value: "app", title: "App" },
] as const;

function Log() {
  const [which, setWhich] = useState<"server" | "app">("server");
  const [lines, setLines] = useState<string[]>();
  const box = useRef<HTMLElement>(null);
  const look = useCallback(async () => {
    const read = await log(which).catch(() => ["The log can't be read."]);
    setLines(read ?? []);
  }, [which]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: the newest is seen each time there are others.
  useLayoutEffect(() => {
    box.current?.scrollTo(0, box.current.scrollHeight);
  }, [lines]);
  useEffect(() => {
    look();
    window.addEventListener("sidegrid-rescue", look);
    return () => window.removeEventListener("sidegrid-rescue", look);
  }, [look]);
  return (
    <section className={styles.part}>
      <h3>The log</h3>
      <Buttons>
        <Segments label="Whose log" options={LOGS} value={which} onValue={setWhich} />
        <Button onClick={() => openFolder("logs")}>Show the folder</Button>
      </Buttons>
      {lines && (
        // biome-ignore lint/a11y/noNoninteractiveTabindex: it is scrolled with the keys.
        <section ref={box} className={styles.log} tabIndex={0} aria-label="What is in the log" data-copy>
          {lines.join("\n") || "Nothing was written down yet."}
        </section>
      )}
    </section>
  );
}

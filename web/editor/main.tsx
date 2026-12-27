import { useCallback, useEffect, useState } from "react";
import { createRoot } from "react-dom/client";
import "../ui/base.css";
import { SHUT, type Shut } from "../studio/editor.ts";
import { Button } from "../ui/button.tsx";
import { Note } from "../ui/note.tsx";
import styles from "./gate.module.css";
import { as, forget, isKey, keptKey, pair } from "./pair.ts";

/** How often it is looked whether other PCs may edit again. */
const LOOK = 5000;

// Its own links begin below this.
if (location.pathname === "/studio") history.replaceState(null, "", `/studio/${location.search}${location.hash}`);

const light = matchMedia("(prefers-color-scheme: light)");
const wear = () => {
  document.documentElement.dataset.look = light.matches ? "light" : "dark";
};
wear();
light.addEventListener("change", wear);

const app = document.getElementById("app") as HTMLElement;

let studio: Promise<unknown> | undefined;
/** Opens the studio with this key, or gives the one that is open a new one: what was typed there is still in it. */
async function open(key: string) {
  studio ??= import("./examples.ts").then(({ showExamples }) => {
    showExamples();
    return import("../studio/main.tsx");
  });
  await studio;
  app.inert = false;
  window.dispatchEvent(new CustomEvent("sidegrid-token", { detail: key }));
}

interface Agent {
  userAgentData?: { mobile: boolean };
}
const isPhone = (navigator as Agent).userAgentData?.mobile ?? /Mobi|Android|iPhone|iPad/.test(navigator.userAgent);

/** A tablet can say that it is a PC. Its page knows that there is no mouse, and how large it is: one with a finger alone is asked first. */
const isTouched =
  matchMedia("(hover: none) and (pointer: coarse)").matches && !matchMedia("(any-pointer: fine)").matches;
const ALL_THE_SAME = "sidegrid-editor-touched";

function Phone({ onGo }: { onGo?: () => void }) {
  return (
    <>
      <h1>The studio is made for a larger screen</h1>
      <p>
        Screens are made with a mouse and a keyboard, on a PC. A phone or a tablet is better as a display: it shows a
        screen, and you use it with your finger.
      </p>
      <p>
        <a href="/">Show a screen here</a>
      </p>
      {onGo && <Button onClick={onGo}>Open the studio all the same</Button>}
    </>
  );
}

function Code({ was, onKey }: { was?: Shut; onKey: (key: string) => void }) {
  const [waits, setWaits] = useState<{ code: string; pc: string }>();
  const [trouble, setTrouble] = useState("");
  useEffect(() => {
    const stop = new AbortController();
    const code = (code: string, pc: string) => setWaits((now) => (now?.code === code ? now : { code, pc }));
    void pair({ code, trouble: setTrouble }, stop.signal).then((key) => key && !stop.signal.aborted && onKey(key));
    const hear = (event: StorageEvent) => isKey(event) && onKey(event.newValue as string);
    window.addEventListener("storage", hear);
    return () => {
      stop.abort();
      window.removeEventListener("storage", hear);
    };
  }, [onKey]);
  return (
    <>
      <h1>{was ? "This PC was sent away" : "Edit from this PC"}</h1>
      {was && <p>Once it is let in again, the studio goes on where it was, with what you typed.</p>}
      {waits && (
        <>
          <p>
            {`On ${waits.pc}, open Sidegrid and go to Screens. Press “Add a display”, then “A browser or another device”, and type this code as “A PC that may edit”:`}
          </p>
          <output className={styles.code} aria-label="Code">
            {waits.code}
          </output>
        </>
      )}
      <p>This PC can then change your screens, widgets, themes and library, and nothing else, until it is sent away.</p>
      {trouble && <Note kind="alert">{trouble}</Note>}
    </>
  );
}

/** The user has switched it off. It goes on by itself when it is on again. */
function Off({ onKey, onAway }: { onKey: (key: string) => void; onAway: () => void }) {
  useEffect(() => {
    const look = async () => {
      const key = keptKey();
      if (!key) return onAway();
      const answer = await fetch("/api/displays", as(key)).catch(() => undefined);
      if (answer?.ok) onKey(key);
      else if (answer?.status === 401) onAway();
    };
    const timer = setInterval(look, LOOK);
    return () => clearInterval(timer);
  }, [onKey, onAway]);
  return (
    <>
      <h1>Other PCs may not edit now</h1>
      <p>
        That is switched on in Settings, under Network, on the PC that runs Sidegrid. The studio then goes on where it
        was, with what you typed.
      </p>
    </>
  );
}

function Gate() {
  const [is, setIs] = useState<"new" | "open" | Shut>(() => (keptKey() ? "open" : "new"));
  const enter = useCallback((key: string) => {
    setIs("open");
    void open(key);
  }, []);
  const away = useCallback(() => setIs("away"), []);
  useEffect(() => {
    const key = keptKey();
    if (key) void open(key);
    const shut = (event: Event) => {
      const { how, key } = (event as CustomEvent<{ how: Shut; key: string }>).detail;
      const now = keptKey();
      // Another tab was let in again meanwhile.
      if (how === "away" && now && now !== key) return void open(now);
      if (how === "away") forget(key);
      app.inert = true;
      setIs(how);
    };
    window.addEventListener(SHUT, shut);
    return () => window.removeEventListener(SHUT, shut);
  }, []);
  if (is === "open") return null;
  return (
    <main className={styles.gate}>
      <div className={styles.card}>
        {is === "off" ? (
          <Off onKey={enter} onAway={away} />
        ) : (
          <Code was={is === "away" ? is : undefined} onKey={enter} />
        )}
      </div>
    </main>
  );
}

/** A phone gets no further than this. Whoever has only a finger can go on, and isn't asked again in this tab. */
function Way() {
  const [isAsked, setAsked] = useState(isPhone || (isTouched && !sessionStorage.getItem(ALL_THE_SAME)));
  if (!isAsked) return <Gate />;
  const go = () => {
    sessionStorage.setItem(ALL_THE_SAME, "yes");
    setAsked(false);
  };
  return (
    <main className={styles.gate}>
      <div className={styles.card}>
        <Phone onGo={isPhone ? undefined : go} />
      </div>
    </main>
  );
}

createRoot(document.getElementById("gate") as HTMLElement).render(<Way />);

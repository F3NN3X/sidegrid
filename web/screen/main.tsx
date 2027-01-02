import { lazy, Suspense, useCallback, useEffect, useState } from "react";
import { createRoot } from "react-dom/client";
import "./screen.css";
import "./pairing.css";
import { hasKey, pair } from "./server.ts";
import { Shown } from "./shown.tsx";

/** Another page can have this one in it many times, or where nobody sees it: then it asks for a code only when somebody wants one. */
const isFramed = window.self !== window.top;

/** The code to type in the studio, until somebody has. */
function Pairing({ done }: { done: () => void }) {
  const [wanted, setWanted] = useState(!isFramed);
  const [waits, setWaits] = useState<{ code: string; pc: string }>();
  const [trouble, setTrouble] = useState("");
  useEffect(() => {
    if (!wanted) return;
    const stop = new AbortController();
    const show = (code: string, pc: string) => {
      setWaits({ code, pc });
      setTrouble("");
    };
    void pair(show, setTrouble, stop.signal).then(() => !stop.signal.aborted && done());
    return () => stop.abort();
  }, [done, wanted]);
  return (
    <main className="pairing">
      {!wanted && (
        <button type="button" onClick={() => setWanted(true)}>
          Show pairing code
        </button>
      )}
      {waits && (
        <>
          <h1>{waits.code}</h1>
          <p>
            Enter this code on <b>{waits.pc}</b>: open Sidegrid › Screens › Add a display › A browser or another device.
          </p>
        </>
      )}
      {trouble && <p role="status">{trouble}</p>}
    </main>
  );
}

function Screen() {
  const [paired, setPaired] = useState(hasKey);
  const done = useCallback(() => setPaired(true), []);
  // The key stays in the address until there is another: a page that is loaded again tries it once more.
  const gone = useCallback(() => setPaired(false), []);
  return paired ? <Shown gone={gone} /> : <Pairing done={done} />;
}

// Another key in the address is another display.
window.addEventListener("hashchange", () => location.reload());

/** Not on the way of a display: it is for a device that is to trust this PC. */
const Certificate = lazy(() => import("./certificate/certificate.tsx"));
const isCertificate = location.pathname === "/certificate";

createRoot(document.getElementById("app") as HTMLElement).render(
  <Suspense>{isCertificate ? <Certificate /> : <Screen />}</Suspense>,
);

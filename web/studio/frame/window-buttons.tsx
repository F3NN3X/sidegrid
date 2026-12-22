import { type ReactNode, useEffect, useState } from "react";
import { close, inApp, isMaximised, maximise, minimise } from "./app.ts";
import styles from "./window-buttons.module.css";

/** A window that is maximised or put back changes its size, and that is all the page sees of it. */
function useMaximised(): boolean {
  const [is, setIs] = useState(false);
  useEffect(() => {
    const look = () => isMaximised().then(setIs);
    look();
    window.addEventListener("resize", look);
    return () => window.removeEventListener("resize", look);
  }, []);
  return is;
}

/** As Windows draws them, and as there not among what Tab goes through: Alt+F4 and the Windows key do the same. */
function Key({ name, kind, press, children }: { name: string; kind: string; press: () => void; children: ReactNode }) {
  return (
    <button type="button" tabIndex={-1} aria-label={name} title={name} className={styles[kind]} onClick={press}>
      <svg viewBox="0 0 10 10" aria-hidden="true">
        {children}
      </svg>
    </button>
  );
}

function Buttons() {
  const isFull = useMaximised();
  return (
    <div className={styles.buttons}>
      <Key name="Minimise" kind="minimise" press={minimise}>
        <path d="M0 5.5h10" />
      </Key>
      <Key name={isFull ? "Restore" : "Maximise"} kind="maximise" press={maximise}>
        {isFull ? <path d="M.5 2.5h7v7h-7zM2.5 2.5v-2h7v7h-2" /> : <path d="M.5.5h9v9h-9z" />}
      </Key>
      <Key name="Close" kind="close" press={close}>
        <path d="m0 0 10 10M10 0 0 10" />
      </Key>
    </div>
  );
}

/** The window's own buttons, at the end of the top line. In a browser there are none. */
export const WindowButtons = () => inApp && <Buttons />;

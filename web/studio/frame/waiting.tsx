import { isEditor } from "../editor.ts";
import { inApp } from "./app.ts";
import styles from "./waiting.module.css";
import { useWrong } from "./wrong.ts";

const CHECK = isEditor
  ? "Check that Sidegrid is running on the other PC."
  : inApp
    ? "Check that Sidegrid is running. Its icon is in the system tray."
    : "Studio opens in the Sidegrid app.";

/** Until the server has told what a section shows. It only comes to be seen when that takes a while, and later what helps. */
export function Waiting() {
  const wrong = useWrong();
  return (
    <div className={styles.waiting}>
      <p>Connecting…</p>
      <p>{wrong ?? CHECK}</p>
    </div>
  );
}

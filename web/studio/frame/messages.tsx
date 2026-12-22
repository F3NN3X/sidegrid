import { useEffect, useState } from "react";
import styles from "./messages.module.css";

/** A sentence is read in that time, and a longer one gets more. */
const SHORT = 3500;
const EACH = 45;

let show: (text: string) => void = () => {};

/** Says that something was done, for a moment. What went wrong is said where it went wrong, and stays there. */
export const say = (text: string) => show(text);

export function Messages() {
  const [said, setSaid] = useState({ text: "" });
  useEffect(() => {
    // Another object each time, so the same words stay as long again.
    show = (text) => setSaid({ text });
    return () => {
      show = () => {};
    };
  }, []);
  useEffect(() => {
    if (!said.text) return;
    const timer = setTimeout(() => setSaid({ text: "" }), Math.max(SHORT, said.text.length * EACH));
    return () => clearTimeout(timer);
  }, [said]);
  return (
    <p role="status" aria-label="Messages" className={styles.message}>
      {said.text}
    </p>
  );
}

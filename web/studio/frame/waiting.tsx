import styles from "./waiting.module.css";

/** Until the server has told what a section shows. It only comes to be seen when that takes a while. */
export const Waiting = () => <p className={styles.waiting}>Waiting for Sidegrid. Studio opens in the desktop app.</p>;

import type { ReactNode } from "react";
import styles from "./parts.module.css";

/** What a section shows in the middle: its parts, each a `<section>`, one under the other and not wider than can be read. */
export const Parts = ({ children }: { children: ReactNode }) => <div className={styles.parts}>{children}</div>;

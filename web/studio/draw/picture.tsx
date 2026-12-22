import type { ComponentProps, CSSProperties } from "react";
import styles from "./picture.module.css";
import { Small } from "./small.tsx";

/** A small picture as large as fits in a box that has a height of its own, so those beside each other are in line. */
export function Picture({ className, ...of }: ComponentProps<typeof Small> & { className?: string }) {
  const { width, height } = of.screen.size;
  return (
    <span className={`${styles.box} ${className}`} style={{ "--shape": width / height } as CSSProperties}>
      <Small {...of} />
    </span>
  );
}

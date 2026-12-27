import type { WirePackage } from "../../formats/types.ts";
import styles from "./rights.module.css";

/** The licence of one that is here, and whose fonts and pictures are in it, as its file has them. */
export function Rights({ own: { license, credits = [] } }: { own: Pick<WirePackage, "license" | "credits"> }) {
  if (!license && credits.length === 0) return null;
  return (
    <div className={styles.rights}>
      {license && <p>{`Licence: ${license}`}</p>}
      {credits.length > 0 && (
        <details>
          <summary>Fonts and pictures by others</summary>
          <ul>
            {[...new Set(credits)].map((credit) => (
              <li key={credit}>{credit}</li>
            ))}
          </ul>
        </details>
      )}
    </div>
  );
}

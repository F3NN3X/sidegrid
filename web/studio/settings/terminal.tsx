import { useEffect, useState } from "react";
import { Switch } from "../../ui/switch.tsx";
import { Line } from "../form/line.tsx";
import { readTerminal, setTerminal } from "../frame/app.ts";
import type { Row } from "./rows.ts";
import styles from "./settings.module.css";

/** It is in no file: PATH itself says whether it is on. */
export function Terminal({ row }: { row: Row }) {
  /** Null where there is nothing to choose. */
  const [isOn, setOn] = useState<boolean | null>();
  const [why, setWhy] = useState<string>();
  useEffect(() => {
    readTerminal().then(setOn, (said) => setWhy(String(said)));
  }, []);
  const choose = async (on: boolean) => {
    try {
      await setTerminal(on);
      setWhy(undefined);
    } catch (said) {
      setWhy(String(said));
    }
    setOn(await readTerminal().catch(() => undefined));
  };
  const hint = isOn === null ? "Available only if you installed Sidegrid with the installer." : row.hint;
  return (
    <>
      <Line label={row.title} hint={hint}>
        <Switch
          checked={isOn === true}
          disabled={typeof isOn !== "boolean"}
          onChange={({ target }) => void choose(target.checked)}
        />
      </Line>
      {why && (
        <small role="alert" className={styles.why}>
          {why}
        </small>
      )}
    </>
  );
}

import { useMemo } from "react";
import { Button } from "../../../ui/button.tsx";
import { useAround } from "../../draw/around.ts";
import { go } from "../../frame/address.ts";
import { hiddenOf } from "./found.ts";
import styles from "./hidden.module.css";

const NONE: readonly never[] = [];

/** Under a list of values: which sources the user has hidden from it, and the way to where they are shown again. */
export function Hidden() {
  const { sources = NONE } = useAround() ?? {};
  const hidden = useMemo(() => hiddenOf(sources), [sources]);
  const [first] = hidden;
  if (!first) return null;
  const titles = hidden.map(({ title }) => title).join(", ");
  return (
    <p className={styles.hidden}>
      <span data-tip={titles}>Hidden: {titles}</span>
      <Button onClick={() => go("sources", "values", first.id, "about")}>Show again</Button>
    </p>
  );
}

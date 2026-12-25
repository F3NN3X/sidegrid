import { useEffect, useRef } from "react";
import { Buttons } from "../../../ui/button.tsx";
import { Details, Group } from "../../../ui/details.tsx";
import { Row } from "../../../ui/rows.tsx";
import { madeBy } from "./find.ts";
import styles from "./package.module.css";
import { useWhole, type WholeProps } from "./whole.tsx";

/** One that is installed, with all there is to say of it, among the others. `on`: somebody was sent here for this one. */
export function Package({ on, ...whole }: WholeProps & { on: boolean }) {
  const { own } = whole;
  const { state, actions, question, more } = useWhole(whole);
  const place = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (on) place.current?.closest("tr")?.scrollIntoView({ block: "nearest" });
  }, [on]);
  return (
    <Row on={on} state={state} title={own.title} tip={own.id} about={madeBy(own)} actions={actions}>
      <div ref={place} className={styles.about}>
        {more}
        {question}
      </div>
    </Row>
  );
}

/** The same beside the others, for one that was chosen among pictures or lines. */
export function InstalledDetails({ onClose, ...whole }: WholeProps & { onClose: () => void }) {
  const { own } = whole;
  const { actions, question, more } = useWhole(whole);
  return (
    <Details title={own.title} about={madeBy(own)} help="packages/what-is-installed" onClose={onClose}>
      <Group>
        {own.title.length > 30 && <b className={styles.name}>{own.title}</b>}
        {actions && <Buttons>{actions}</Buttons>}
        {question}
        <div className={styles.about} data-beside>
          {more}
        </div>
        {own.shared && <p>Somebody exported it, or it was a file by itself. No publisher stands behind it.</p>}
        <p className={styles.id}>
          Its name is <code>{own.id}</code>
        </p>
      </Group>
    </Details>
  );
}

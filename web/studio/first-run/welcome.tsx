import { useState } from "react";
import { Icon, type IconName } from "../../ui/icon.tsx";
import { Note } from "../../ui/note.tsx";
import type { FirstStart } from "../frame/first-start.ts";
import { FromFile } from "../pick/backup/from-file.tsx";
import { useBackups } from "../pick/backup/list.ts";
import { PutBack } from "../pick/backup/put-back.tsx";
import { Before } from "./before.tsx";
import styles from "./first-run.module.css";

const WHAT: { icon: IconName; title: string; about: string }[] = [
  { icon: "sources", title: "Values", about: "What your PC, your apps and your servers say, all the time." },
  { icon: "screens", title: "Screens", about: "What you make of them: pages with widgets, in the size of a display." },
  { icon: "monitor", title: "Displays", about: "Where a screen is shown: a monitor of this PC, or a tablet." },
];

export function Welcome({ earlier }: Pick<FirstStart, "earlier">) {
  const { all, last } = useBackups();
  const [isBrought, setBrought] = useState(false);
  const backup = isBrought ? all?.backups.find(({ name }) => name === last) : undefined;
  return (
    <>
      <ul className={styles.what}>
        {WHAT.map(({ icon, title, about }) => (
          <li key={title}>
            <Icon name={icon} />
            <b>{title}</b>
            <span>{about}</span>
          </li>
        ))}
      </ul>
      {earlier && <Before earlier={earlier} />}
      <section className={styles.backup} aria-label="Use a backup">
        <p>Do you come from another PC, with a backup of Sidegrid 2.0?</p>
        <FromFile onBrought={() => setBrought(true)}>Use a backup</FromFile>
        {backup?.problem && <Note kind="alert">{backup.problem}</Note>}
      </section>
      {backup?.inside && (
        <PutBack backup={backup} inside={backup.inside} now={all?.now} onClose={() => setBrought(false)} />
      )}
    </>
  );
}

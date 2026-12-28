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
  { icon: "sources", title: "Values", about: "Live readings from your PC, apps and servers." },
  { icon: "screens", title: "Screens", about: "Layouts of pages and widgets sized for a display." },
  { icon: "monitor", title: "Displays", about: "Where your screen appears, such as a monitor or tablet." },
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
      <section className={styles.backup} aria-label="Restore backup…">
        <p>Moving from another PC with a Sidegrid backup?</p>
        <FromFile onBrought={() => setBrought(true)}>Restore backup…</FromFile>
        {backup?.problem && <Note kind="alert">{backup.problem}</Note>}
      </section>
      {backup?.inside && (
        <PutBack backup={backup} inside={backup.inside} now={all?.now} onClose={() => setBrought(false)} />
      )}
    </>
  );
}

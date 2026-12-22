import { type ReactNode, useState } from "react";
import { Button } from "../../../ui/button.tsx";
import { Dialog } from "../../../ui/dialog.tsx";
import { Text } from "../../../ui/field.tsx";
import { Icon } from "../../../ui/icon.tsx";
import { useFile } from "../../files/use.ts";
import { Sign } from "../picture/programs.tsx";
import { ProgramForm } from "./form.tsx";
import { useMet } from "./known.ts";
import type { Entry } from "./list.ts";
import styles from "./program.module.css";

interface Props {
  chosen?: string;
  /** One of the user's list, by its id. */
  onChoose: (id: string) => void;
  onClose: () => void;
}

const same = (a: string, b: string) => a.toLowerCase() === b.toLowerCase();

function One(props: { title: string; about: string; sign: ReactNode; isOn?: boolean; onPress: () => void }) {
  return (
    <li>
      <button type="button" aria-current={props.isOn || undefined} onClick={props.onPress}>
        {props.sign}
        <span>
          <b>{props.title}</b>
          <small>{props.about}</small>
        </span>
      </button>
    </li>
  );
}

/** Which program a key starts: one that is allowed already, or another one, which is looked at whole and allowed first. */
export function ProgramChooser({ chosen, onChoose, onClose }: Props) {
  const { doc } = useFile("settings");
  const met = useMet();
  const [typed, setTyped] = useState("");
  const [isNew, setNew] = useState<Pick<Entry, "title" | "run"> | true>();
  if (isNew)
    return (
      <ProgramForm from={isNew === true ? undefined : isNew} onAllowed={onChoose} onClose={() => setNew(undefined)} />
    );
  const is = ({ title }: { title: string }) => title.toLowerCase().includes(typed.trim().toLowerCase());
  const approved = doc?.safety?.approved ?? [];
  const signOf = (run: string) => {
    const known = met?.find((one) => same(one.run, run));
    return known ? <Sign id={known.id} /> : <Icon name="power" />;
  };
  const mine = approved.filter(is);
  const others = (met ?? []).filter((one) => is(one) && !approved.some(({ run }) => same(run, one.run)));
  return (
    <Dialog
      help="programs/starting-a-program"
      title="Which program"
      onClose={onClose}
      foot={
        <Button icon="plus" disabled={!doc} onClick={() => setNew(true)}>
          Another one, from its file
        </Button>
      }
    >
      {approved.length + (met?.length ?? 0) > 8 && (
        <Text
          type="search"
          aria-label="Search the programs"
          placeholder="Search"
          value={typed}
          onChange={({ target }) => setTyped(target.value)}
        />
      )}
      {mine.length > 0 && (
        <section className={styles.list}>
          <h3>On your list</h3>
          <ul aria-label="On your list">
            {mine.map(({ id, title, run, with: given }) => (
              <One
                key={id}
                title={title}
                about={[run, ...(given ?? [])].join(" ")}
                sign={signOf(run)}
                isOn={id === chosen}
                onPress={() => onChoose(id)}
              />
            ))}
          </ul>
        </section>
      )}
      {others.length > 0 && (
        <section className={styles.list}>
          <h3>Known on this PC</h3>
          <small>You see what is started, and allow it, before a key gets it.</small>
          <ul aria-label="Known on this PC">
            {others.map(({ id, title, run }) => (
              <One key={id} title={title} about={run} sign={<Sign id={id} />} onPress={() => setNew({ title, run })} />
            ))}
          </ul>
        </section>
      )}
      {met && mine.length + others.length === 0 && (
        <p className={styles.none}>
          {typed.trim() ? "Nothing is called this." : "No program is known yet. Choose one from its file."}
        </p>
      )}
    </Dialog>
  );
}

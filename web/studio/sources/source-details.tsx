import { type ReactNode, useMemo } from "react";
import { own } from "../../engine/own.ts";
import type { WireSource } from "../../formats/types.ts";
import { Buttons } from "../../ui/button.tsx";
import { Details, Group } from "../../ui/details.tsx";
import { Text } from "../../ui/field.tsx";
import { Note } from "../../ui/note.tsx";
import { Switch } from "../../ui/switch.tsx";
import { withHidden, withSourceName } from "../files/at-sources.ts";
import { troubleOf } from "../files/trouble.ts";
import { useFile } from "../files/use.ts";
import { Line } from "../form/line.tsx";
import { valuesIn } from "./cards.ts";
import styles from "./value-details.module.css";

interface Props {
  source: WireSource;
  count: number;
  onClose?: () => void;
  /** Where it leads to. */
  children?: ReactNode;
}

/** One source: what the user calls it, and whether its values are offered. Both are only in the settings: what reads it goes on by its id. */
export function SourceDetails({ source, count, onClose, children }: Props) {
  const { file, ...settings } = useFile("settings");
  const { id, title, given = title, about } = source;
  const now = own(settings.doc?.sources?.names, id);
  const isHidden = useMemo(() => settings.doc?.sources?.hidden?.includes(id) ?? false, [settings.doc, id]);
  const trouble = troubleOf(settings);
  const call = (name: string | undefined) =>
    file.change((doc) => withSourceName(doc, id, name), { as: `sources.${id}`, isTyped: name !== undefined });
  return (
    <Details title={title} about={valuesIn(count)} onClose={onClose}>
      <Group>
        {about && <p className={styles.dim}>{about}</p>}
        {children && <Buttons>{children}</Buttons>}
        <Line
          label="Your name for it"
          isTall
          hint="Shown wherever the source is named."
          onReset={now === undefined ? undefined : () => call(undefined)}
        >
          <Text
            value={now ?? ""}
            placeholder={now === undefined ? given : `It came as ${given}`}
            maxLength={60}
            disabled={!settings.doc}
            onChange={({ target }) => call(target.value.trim() === "" ? undefined : target.value)}
          />
        </Line>
        <Line
          label="Offer its values"
          hint={
            isHidden
              ? "They aren't in the list where a value is chosen. Cards and rules that use them go on as they are."
              : "Off: they aren't in the list any more where a value is chosen. Cards and rules that use them go on."
          }
        >
          <Switch
            checked={!isHidden}
            disabled={!settings.doc}
            onChange={({ target }) => file.change((doc) => withHidden(doc, id, !target.checked))}
          />
        </Line>
        {trouble && <Note kind="alert">{trouble}</Note>}
      </Group>
    </Details>
  );
}

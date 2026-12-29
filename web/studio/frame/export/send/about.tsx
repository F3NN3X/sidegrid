// The second step: what the package says of itself.
import type { ReactNode } from "react";
import type { WireSendAbout } from "../../../../formats/types.ts";
import { Choice } from "../../../../ui/choice.tsx";
import { Field, Text, useField } from "../../../../ui/field.tsx";
import { Note } from "../../../../ui/note.tsx";
import { useWhen } from "../../../draw/when.ts";
import styles from "./send.module.css";

export interface Filled extends Pick<WireSendAbout, "short" | "title" | "about" | "license" | "version"> {
  /** A line for each. */
  credits: string;
  changes: string;
}

export const filledIn = ({ short, title, about, license, version, credits }: WireSendAbout): Filled => ({
  ...{ short, title, about, license, version },
  credits: credits.join("\n"),
  changes: "",
});

const RESERVED = "All rights reserved";
const LICENCES = [
  { value: "MIT", title: "MIT: anybody may use and change it, and names you" },
  { value: "CC-BY-4.0", title: "CC BY 4.0: the same, for pictures and texts" },
  { value: "CC-BY-SA-4.0", title: "CC BY-SA 4.0: the same, and changes stay as free" },
  { value: "GPL-3.0-or-later", title: "GPL 3.0: code made from it stays open" },
  { value: RESERVED, title: "All rights reserved: anybody may use it, and nobody may change it or pass it on" },
];
const OTHER = "other";

const Area = (props: { value: string; rows: number; maxLength: number; onValue: (value: string) => void }) => {
  const { onValue, ...rest } = props;
  return (
    <textarea className={styles.area} {...useField()} {...rest} onChange={(event) => onValue(event.target.value)} />
  );
};

interface Props {
  about: WireSendAbout;
  publisher: string;
  filled: Filled;
  onFill: (more: Partial<Filled>) => void;
}

export function About({ about, publisher, filled, onFill }: Props) {
  const when = useWhen();
  const { last, id, fixed, author } = about;
  const line = (label: string, key: "title" | "about" | "version", most: number, hint?: ReactNode) => (
    <Field label={label} hint={hint}>
      <Text value={filled[key]} maxLength={most} onChange={(event) => onFill({ [key]: event.target.value })} />
    </Field>
  );
  const isListed = filled.license === "" || LICENCES.some(({ value }) => value === filled.license);
  const news = (
    <Field label="What's new" hint="Everybody can read this. Whoever has it already reads it with the update.">
      <Area rows={3} maxLength={10_000} value={filled.changes} onValue={(changes) => onFill({ changes })} />
    </Field>
  );
  const before = last && (
    <p
      className={styles.dim}
    >{`You sent ${id} ${last.version} on ${when(last.at, "day")}. This is its next version.`}</p>
  );
  if (fixed)
    return (
      <>
        <p>
          <b>{filled.title}</b> {filled.version}
        </p>
        {before}
        <p>{`By ${author}`}</p>
        {filled.about && <p>{filled.about}</p>}
        <p className={styles.dim}>
          Its file sidegrid.json says all this. To change it, edit that file and install the package from its folder
          again.
        </p>
        {news}
      </>
    );
  return (
    <>
      {before}
      <Field
        label="Name on Themely"
        hint={
          id
            ? "With another name it is another package, and whoever has this one gets no update."
            : "Small letters, digits and dashes. It can't be changed later."
        }
      >
        <span className={styles.name}>
          <span>{publisher}.</span>
          <Text
            data-short
            value={filled.short}
            maxLength={48}
            onChange={(event) => onFill({ short: event.target.value })}
          />
        </span>
      </Field>
      <p className={styles.dim}>
        It says it is by <b>{author}</b>, your publisher name. What your account is called isn't in it.
      </p>
      {line("Title", "title", 60)}
      {line("Description", "about", 300, "One or two sentences.")}
      <Field label="Licence" hint="What others may do with it.">
        <Choice
          value={isListed ? filled.license : OTHER}
          options={[
            ...(filled.license === "" ? [{ value: "", title: "Choose a licence" }] : []),
            ...LICENCES,
            { value: OTHER, title: "Another one" },
          ]}
          onChange={({ target }) => onFill({ license: target.value === OTHER ? " " : target.value })}
        />
      </Field>
      {!isListed && (
        <Field label="Its short name" hint="As SPDX writes it, such as Apache-2.0.">
          <Text
            value={filled.license.trimStart()}
            maxLength={60}
            onChange={(event) => onFill({ license: event.target.value || " " })}
          />
        </Field>
      )}
      <Field
        label="Made by others"
        hint="A line for each font, picture and piece of code that somebody else made: what it is, by whom, and its licence. Fonts from your library are added by themselves."
      >
        <Area rows={2} maxLength={20_000} value={filled.credits} onValue={(credits) => onFill({ credits })} />
      </Field>
      {line("Version", "version", 40, "Three numbers. Each version is higher than the one before.")}
      {news}
      {!id && (
        <Note>
          <p>Themely signs the package after its checks. You need no key for that.</p>
        </Note>
      )}
    </>
  );
}

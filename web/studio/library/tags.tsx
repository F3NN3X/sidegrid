import { type FormEvent, useId, useState } from "react";
import type { Library } from "../../formats/types.ts";
import { Button } from "../../ui/button.tsx";
import { Field, Text } from "../../ui/field.tsx";
import { Note } from "../../ui/note.tsx";
import { useFile } from "../files/use.ts";
import styles from "./tags.module.css";

/** As in the library's schema. */
const [LONGEST, MOST] = [40, 30];

/** The document that has the tags of all files. */
export const useTags = () => useFile("library");

export const tagsOf = (doc: Library | undefined, name: string): readonly string[] =>
  doc?.files.find((file) => file.id === name)?.tags ?? [];

/** Every tag there is, with how many of these files have it. */
export function allTags(doc: Library | undefined, names: ReadonlySet<string>): [tag: string, count: number][] {
  const counts = new Map<string, number>();
  for (const { id, tags } of doc?.files ?? [])
    if (names.has(id)) for (const tag of tags) counts.set(tag, (counts.get(tag) ?? 0) + 1);
  return [...counts].sort(([a], [b]) => a.localeCompare(b));
}

/** The document with other tags for these files. One without tags isn't in it. */
function withTags(doc: Library, names: readonly string[], change: (tags: string[]) => string[]): Library {
  const others = doc.files.filter((file) => !names.includes(file.id));
  const changed = names.map((id) => ({ id, tags: change([...tagsOf(doc, id)]) }));
  return { ...doc, files: [...others, ...changed.filter(({ tags }) => tags.length > 0)] };
}

/** The tags of what is chosen: a press takes one away, and a new one is typed. Of several files it has those that any of them has. */
export function Tags({ names }: { names: readonly string[] }) {
  const { doc, file, is, why } = useTags();
  const [typed, setTyped] = useState("");
  const known = useId();
  const all = new Set(doc?.files.map(({ id }) => id));
  const own = [...new Set(names.flatMap((name) => tagsOf(doc, name)))].sort((a, b) => a.localeCompare(b));
  const add = (event: FormEvent) => {
    event.preventDefault();
    const tag = typed.trim();
    setTyped("");
    if (!tag) return;
    file.change((now) => withTags(now, names, (tags) => [...new Set([...tags, tag])].slice(0, MOST)));
  };
  const drop = (tag: string) => file.change((now) => withTags(now, names, (tags) => tags.filter((one) => one !== tag)));
  return (
    <>
      {own.length > 0 && (
        <ul className={styles.tags} aria-label="Tags">
          {own.map((tag) => (
            <li key={tag}>
              <span>{tag}</span>
              <Button kind="bare" icon="close" tip={`Remove tag ${tag}`} onClick={() => drop(tag)} />
            </li>
          ))}
        </ul>
      )}
      <form onSubmit={add}>
        <Field label="New tag" hint="Press Enter to add the tag. Search by tag to find these files.">
          <Text
            value={typed}
            maxLength={LONGEST}
            list={known}
            disabled={!doc}
            onChange={(event) => setTyped(event.target.value)}
          />
        </Field>
        <datalist id={known}>
          {allTags(doc, all).map(([tag]) => (
            <option key={tag} value={tag} />
          ))}
        </datalist>
      </form>
      {(is === "refused" || is === "waiting" || is === "broken") && (
        <Note kind="alert">The tags aren't saved: {why}</Note>
      )}
    </>
  );
}

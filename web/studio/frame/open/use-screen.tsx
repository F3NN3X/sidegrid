// A screen of a package is used as a copy: that is the user's own, and shows what they connected.
import { useEffect, useState } from "react";
import type { Screen, WireConnectionKind, WireConnectionKinds } from "../../../formats/types.ts";
import { Button, Buttons } from "../../../ui/button.tsx";
import { Choice } from "../../../ui/choice.tsx";
import { Field } from "../../../ui/field.tsx";
import { Note } from "../../../ui/note.tsx";
import { type Around, useAround } from "../../draw/around.ts";
import { ownOf } from "../../draw/own.ts";
import { copy, idFor } from "../../files/whole.ts";
import { ask } from "../../server.ts";
import { go } from "../address.ts";
import { say } from "../messages.tsx";
import styles from "./package-question.module.css";

/** What it reads, the plugin of a package as pkg.acme.box or a source of Sidegrid's own, each with the widgets that do. */
function sourcesOf(screen: Screen, { widgets }: Around): Map<string, Set<string>> {
  const found = new Map<string, Set<string>>();
  const add = (source: string, title?: string) => {
    const titles = found.get(source) ?? new Set();
    if (title) titles.add(title);
    found.set(source, titles);
  };
  const look = (value: unknown): void => {
    if (typeof value === "string") {
      const [, package_] = /\bpkg\.([a-z0-9-]+\.[a-z0-9-]+)\.\*/.exec(value) ?? [];
      if (package_) add(`pkg.${package_}`);
      return;
    }
    if (typeof value !== "object" || value === null) return;
    const { widget, connections } = value as Record<string, unknown>;
    if (typeof widget === "string" && connections !== "all") {
      const doc = widgets.get(widget)?.doc;
      const [from = ""] = widget.split("/");
      if (doc) add(doc.source ?? `pkg.${from}`, doc.title);
    }
    Object.keys(value).forEach(look);
    Object.values(value).forEach(look);
  };
  look(screen);
  return found;
}

/** The kinds of connection it shows something of, each with what the user has of it. */
function wantedBy(screen: Screen, around: Around, kinds: WireConnectionKind[]) {
  const sources = sourcesOf(screen, around);
  return kinds.flatMap((kind) => {
    const [from, own] = kind.for.split("/");
    const source = own === undefined ? kind.for : `pkg.${from}`;
    const titles = sources.get(source);
    if (!titles) return [];
    const all =
      own === undefined
        ? around.places.filter((one) => one.of === source)
        : around.connections.filter((one) => one.of === source && one.kind === own);
    return [{ kind, all, by: listed.format(titles) }];
  });
}

const listed = new Intl.ListFormat("en", { type: "conjunction" });

/** For the button that is next once what had the focus is gone. */
export const takeFocus = (button: HTMLButtonElement | null) => button?.focus();

interface Props {
  /** Its name, such as shared.desk-1a2b3c4d/desk. */
  name: string;
  /** It is what the user does next, so its button takes the focus. */
  isNext?: boolean;
  /** It is a copy now, and Edit is open with it. */
  onDone: () => void;
}

/** Asks which connections it is to show, and makes it one of the user's own. It never takes the place of another one. */
export function UseScreen({ name, isNext, onDone }: Props) {
  const around = useAround();
  const [kinds, setKinds] = useState<WireConnectionKind[]>();
  const [chosen, setChosen] = useState<Record<string, string>>({});
  const [isBusy, setBusy] = useState(false);
  const [why, setWhy] = useState<string>();
  useEffect(() => {
    ask("/api/connection-kinds")
      .then(async (answer) => (answer.ok ? ((await answer.json()) as WireConnectionKinds).kinds : []))
      .catch(() => [])
      .then(setKinds);
  }, []);
  const screen = around?.screens.get(name)?.doc;
  if (!around || !screen || !kinds) return <p>One moment</p>;
  const wanted = wantedBy(screen, around, kinds);
  const missing = wanted.filter(({ all }) => all.length === 0);
  const pick = ({ kind, all }: (typeof wanted)[number]) => chosen[kind.for] ?? all[0]?.id;
  const make = async () => {
    setBusy(true);
    setWhy(undefined);
    const id = idFor(screen.title, new Set(ownOf(around).map((one) => one.id)), "screen");
    const connections = Object.fromEntries(
      wanted.flatMap((one) => {
        const id = pick(one);
        return id ? [[one.kind.for, id]] : [];
      }),
    );
    const not = await copy("screens", id, { from: name, connections });
    setBusy(false);
    if (not) return setWhy(not.say);
    say(`“${screen.title}” is one of your screens now.`);
    onDone();
    go("edit", id);
  };
  const connect = (kind: string) => {
    onDone();
    go("sources", "connections", "add", kind);
  };
  return (
    <section className={styles.use} aria-label={`Use ${screen.title}`}>
      <h3>{screen.title}</h3>
      {wanted
        .filter(({ all }) => all.length > 0)
        .map((one) => (
          <Field key={one.kind.for} label={one.by ? `${one.kind.title} for ${one.by}` : one.kind.title}>
            <Choice
              value={pick(one)}
              options={one.all.map(({ id, name }) => ({ value: id, title: name }))}
              onChange={({ target }) => setChosen({ ...chosen, [one.kind.for]: target.value })}
            />
          </Field>
        ))}
      {missing.map(({ kind, by }) => (
        <Note key={kind.for}>
          <p>{`For ${by || "some of it"} you have no connection yet: ${kind.title}. Until then that stays empty.`}</p>
          <Button onClick={() => connect(kind.for)}>{`Connect: ${kind.title}`}</Button>
        </Note>
      ))}
      {why && (
        <Note kind="alert">
          <p>{why}</p>
        </Note>
      )}
      <Buttons>
        <Button
          ref={isNext ? takeFocus : undefined}
          kind="main"
          disabled={isBusy}
          aria-label={`Add ${screen.title} to my screens`}
          onClick={make}
        >
          Add to my screens
        </Button>
      </Buttons>
    </section>
  );
}

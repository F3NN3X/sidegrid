// A screen of a package is used as a copy: that is the user's own, and shows what they connected.
import { Fragment, useEffect, useState } from "react";
import type { Alert, Screen, WireConnectionKind, WireConnectionKinds } from "../../../formats/types.ts";
import { Button, Buttons } from "../../../ui/button.tsx";
import { Choice } from "../../../ui/choice.tsx";
import { Field } from "../../../ui/field.tsx";
import { Note } from "../../../ui/note.tsx";
import { Tick } from "../../../ui/switch.tsx";
import { type Around, useAround } from "../../draw/around.ts";
import { ownOf } from "../../draw/own.ts";
import { copySaying, idFor } from "../../files/whole.ts";
import { ask } from "../../server.ts";
import { go } from "../address.ts";
import { say } from "../messages.tsx";
import styles from "./package-question.module.css";

/** What it reads, the plugin of a package as pkg.acme.box or a source of Sidegrid's own, each with the widgets that do. */
function sourcesOf(part: unknown, { widgets }: Around): Map<string, Set<string>> {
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
  look(part);
  return found;
}

/** The kinds of connection it shows something of, each with what the user has of it. */
function wantedBy(screen: Screen, around: Around, kinds: WireConnectionKind[]) {
  const sources = sourcesOf(screen, around);
  const pages = screen.pages.map((page) => ({ page, sources: sourcesOf(page, around) }));
  const rest = sourcesOf({ ...screen, pages: [] }, around);
  return kinds.flatMap((kind) => {
    const [from, own] = kind.for.split("/");
    const source = own === undefined ? kind.for : `pkg.${from}`;
    const titles = sources.get(source);
    if (!titles) return [];
    const all =
      own === undefined
        ? around.places.filter((one) => one.of === source)
        : around.connections.filter((one) => one.of === source && one.kind === own);
    return [
      {
        kind,
        source,
        all,
        by: listed.format(titles),
        /** The pages that show one, and whether anything beside the pages does. */
        pages: pages.flatMap(({ page, sources }) => (sources.has(source) ? [page] : [])),
        isBeside: rest.has(source),
      },
    ];
  });
}

const listed = new Intl.ListFormat("en", { type: "conjunction" });
const either = new Intl.ListFormat("en", { type: "disjunction" });

/** Where it comes, and what it would read. */
const aboutOf = ({ screens, notice }: Alert) =>
  [
    screens ? "On this screen." : "On all your screens.",
    notice && "It shows notifications of Windows, so it is added switched off.",
  ]
    .filter(Boolean)
    .join(" ");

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
  /** For which kinds each page has one of its own, and which. */
  const [split, setSplit] = useState<Record<string, boolean>>({});
  const [onPages, setOnPages] = useState<Record<string, Record<string, string>>>({});
  const [isWithAlerts, setWithAlerts] = useState(false);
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
  // Where a source has several kinds, one of them is enough: a NAS or an Unraid server.
  const missing = [...new Set(wanted.map(({ source }) => source))]
    .map((source) => wanted.filter((one) => one.source === source))
    .filter((kinds) => kinds.every(({ all }) => all.length === 0));
  const pick = ({ kind, all }: (typeof wanted)[number]) => chosen[kind.for] ?? all[0]?.id;
  const pickOn = (page: string, one: (typeof wanted)[number]) => onPages[page]?.[one.kind.for] ?? pick(one);
  const { alerts = [] } = screen;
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
    const pages: Record<string, Record<string, string>> = {};
    for (const one of wanted.filter(({ kind, all }) => split[kind.for] && all.length > 0))
      for (const { id } of one.pages) pages[id] = { ...pages[id], [one.kind.for]: pickOn(id, one) as string };
    const { not, say: more } = await copySaying("screens", id, {
      from: name,
      connections,
      pages,
      alerts: isWithAlerts,
    });
    setBusy(false);
    if (not && not.code !== "alerts") return setWhy(not.say);
    say([`“${screen.title}” is one of your screens now.`, not?.say ?? more].filter(Boolean).join(" "));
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
        .map((one) => {
          const { kind, all, by, pages, isBeside } = one;
          const field = (key: string, label: string, value: string | undefined, onValue: (id: string) => void) => (
            <Field key={key} label={label}>
              <Choice
                value={value}
                options={all.map(({ id, name }) => ({ value: id, title: name }))}
                onChange={({ target }) => onValue(target.value)}
              />
            </Field>
          );
          const isSplit = split[kind.for] === true;
          const forAll = (label: string) =>
            field("all", label, pick(one), (id) => setChosen({ ...chosen, [kind.for]: id }));
          return (
            <Fragment key={kind.for}>
              {isSplit
                ? pages.map((page) =>
                    field(page.id, `${kind.title} on ${page.title}`, pickOn(page.id, one), (id) =>
                      setOnPages({ ...onPages, [page.id]: { ...onPages[page.id], [kind.for]: id } }),
                    ),
                  )
                : forAll(by ? `${kind.title} for ${by}` : kind.title)}
              {isSplit && isBeside && forAll(`${kind.title} beside the pages`)}
              {all.length > 1 && pages.length > 1 && (
                <Tick checked={isSplit} onChange={({ target }) => setSplit({ ...split, [kind.for]: target.checked })}>
                  Choose it for each page
                </Tick>
              )}
            </Fragment>
          );
        })}
      {missing.map((kinds) => (
        <Note key={kinds[0]?.source}>
          <p>{`For ${kinds[0]?.by || "some of it"} you have no connection yet: ${either.format(kinds.map(({ kind }) => kind.title))}. Until then that stays empty.`}</p>
          {kinds.map(({ kind }) => (
            <Button key={kind.for} onClick={() => connect(kind.for)}>{`Connect: ${kind.title}`}</Button>
          ))}
        </Note>
      ))}
      {alerts.length > 0 && (
        <div className={styles.alerts}>
          <Tick checked={isWithAlerts} onChange={({ target }) => setWithAlerts(target.checked)}>
            Add its alerts to mine too
          </Tick>
          <ul>
            {alerts.map((alert) => (
              <li key={alert.id}>
                {alert.title}
                <small>{aboutOf(alert)}</small>
              </li>
            ))}
          </ul>
          <small>One that needs something you don't have is added switched off too. You find them under Rules.</small>
        </div>
      )}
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

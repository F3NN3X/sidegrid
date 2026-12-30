import { type FormEvent, type KeyboardEvent, useLayoutEffect, useRef, useState } from "react";
import type {
  ConnectionField,
  WireConnection,
  WireConnectionKind,
  WirePlace,
  WirePlaces,
  WireRemovedConnection,
  WireSignIn,
  WireTried,
  WireTypedConnection,
} from "../../../formats/types.ts";
import { Button, Buttons } from "../../../ui/button.tsx";
import { Choice } from "../../../ui/choice.tsx";
import { Details, Group } from "../../../ui/details.tsx";
import { Field, Text } from "../../../ui/field.tsx";
import { Note } from "../../../ui/note.tsx";
import { Switch, Tick } from "../../../ui/switch.tsx";
import { useIsOpen } from "../../files/on-its-way.ts";
import { same } from "../../files/parts.ts";
import { isTyped, leave, useUnsaved } from "../../frame/unsaved.tsx";
import { useBeforeQuit } from "../../frame/update/before-quit.ts";
import { ask, send, whyNot } from "../../server.ts";
import { Copied } from "./copied.tsx";
import styles from "./form.module.css";
import { RemoveQuestion } from "./remove-question.tsx";
import { type Begun, signIn, ToDo, useToDo } from "./sign-in.tsx";

/** The field that a sign-in on Steam's page fills in. */
const ACCOUNT = "account";
/** Whether a sign-in can have made the one of the other: nothing else is different. */
const isSignedIn = (one: WireConnection, other: WireConnection) => {
  const rest = ({ title, address, certificate, fields: { [ACCOUNT]: _, ...fields }, secrets }: WireConnection) => ({
    ...{ title, address, certificate, fields, secrets },
  });
  return same(rest(one), rest(other));
};

/** What sealing does, and what it doesn't. */
const KEPT = "Encrypted for your Windows account. Other apps running as you may still read it.";
const GONE = "Server not responding. Check that Sidegrid is running.";
/** What a new line to Discord does, as a new sign-in, another Client ID and no connection at all bring one. */
const UNMUTES =
  "You are in a Discord call, and Sidegrid muted you. If you sign in again, change the Client ID, or turn off or remove this, Discord will probably unmute you. Mute yourself in Discord first.";
/** What is typed in it, among what isn't saved. */
export const FORM = "connection";

/** Whether a secret is asked for again. What was kept for it is no good any more. */
const isLost = (saved: WireConnection | undefined, id: string) => saved?.state === "key" && saved.secrets.includes(id);

function Filled({ field, saved }: { field: ConnectionField; saved?: WireConnection }) {
  const { id, title } = field;
  const now = saved?.fields[id] ?? ("default" in field ? field.default : undefined);
  const name = `field:${id}`;
  const input = () => {
    switch (field.type) {
      case "secret": {
        const kept = saved?.secrets.includes(id) && !isLost(saved, id);
        return <Text name={name} type="password" autoComplete="new-password" placeholder={kept ? "Kept" : ""} />;
      }
      case "switch":
        return <Switch name={name} defaultChecked={now === true} />;
      case "choice":
        return <Choice name={name} defaultValue={String(now)} options={field.options} />;
      case "number":
        return (
          <Text name={name} type="number" step="any" min={field.min} max={field.max} defaultValue={now as number} />
        );
      case "words":
        return <Text name={name} defaultValue={((now as string[]) ?? []).join(", ")} />;
      default:
        return <Text name={name} defaultValue={(now as string) ?? ""} maxLength={300} />;
    }
  };
  const hint = [field.hint, field.type === "secret" && KEPT].filter(Boolean).join(" ");
  return (
    <Field label={title} hint={hint} across={field.type === "switch"}>
      {input()}
    </Field>
  );
}

/** What a choice is before it was changed. */
const before = (kind: WireConnectionKind, saved: WireConnection | undefined, id: string) => {
  const field = kind.fields.find((one) => one.id === id);
  return saved?.fields[id] ?? (field && "default" in field ? field.default : undefined);
};

/** The fields that are asked for. Some are only while a choice is what they need. */
const askedOf = (kind: WireConnectionKind, chosen: (id: string) => unknown) =>
  kind.fields.filter((field) =>
    (kind.onlyWith ?? []).every((only) => only.field !== field.id || only.is.includes(String(chosen(only.with)))),
  );

/** What is chosen now. What depends on it is shown as it was before anybody changed it, so that is what it is. */
const choose = (kind: WireConnectionKind, chosen: Record<string, string>, id: string, value: string) => {
  const gone = (kind.onlyWith ?? []).filter((only) => only.with === id).map((only) => only.field);
  const kept = Object.entries(chosen).filter(([own]) => !gone.includes(own));
  return { ...Object.fromEntries(kept), [id]: value };
};

/** A device's address without what every one has. */
const shortened = (address: string | undefined) => address?.replace(/^snmp:\/\/(.*?)(:161)?$/, "$1");

/** A server at home signs its own certificate. The user can take that one, once the server says the same fingerprint. */
function Certificate({ shown, before }: { shown: string; before?: string }) {
  return (
    <div className={styles.certificate}>
      <b>
        {before
          ? "This server's certificate has changed. Verify it before reconnecting."
          : "Sidegrid can't verify this server's certificate."}
      </b>
      <p>
        Server certificate fingerprint (SHA-256) <code>{fingerprint(shown)}</code>
      </p>
      <p>Compare this fingerprint with the one on the server. If they differ, don't accept the certificate.</p>
      <Tick name="certificate" value={shown}>
        Fingerprints match. Trust this certificate only.
      </Tick>
    </div>
  );
}

/** As servers and browsers write it. */
const fingerprint = (certificate: string) =>
  (certificate.replace("sha256:", "").toUpperCase().match(/../g) ?? []).join(":");

/** What a field holds, as the server takes it. */
function heldBy(field: ConnectionField, typed: FormData): unknown {
  const text = String(typed.get(`field:${field.id}`) ?? "").trim();
  switch (field.type) {
    case "switch":
      return typed.has(`field:${field.id}`);
    case "number":
      return text === "" ? undefined : Number(text);
    case "words":
      return text.split(",").flatMap((word) => word.trim() || []);
    default:
      return text || undefined;
  }
}

function read(form: HTMLFormElement, kind: WireConnectionKind, place: Place | undefined, saved?: WireConnection) {
  const typed = new FormData(form);
  const text = (name: string) => String(typed.get(name) ?? "").trim() || undefined;
  const body: WireTypedConnection = { for: kind.for, title: text("title"), address: text("address") };
  body.certificate = text("certificate");
  body.fields = { ...place };
  body.secrets = {};
  if (saved) body.id = saved.id;
  if (place) body.title = place.place;
  for (const field of askedOf(kind, (id) => typed.get(`field:${id}`))) {
    if (kind.place && field.id === "place") continue;
    if (field.type !== "secret") {
      body.fields[field.id] = heldBy(field, typed);
      continue;
    }
    const secret = String(typed.get(`field:${field.id}`) ?? "");
    // Left empty it stays as it is. When there is nothing left to stay, it is none.
    if (secret || isLost(saved, field.id)) body.secrets[field.id] = secret;
  }
  return body;
}

interface Place {
  place: string;
  latitude: number;
  longitude: number;
  timezone?: string;
}

const called = (place: WirePlace) => [place.name, place.region, place.country].filter(Boolean).join(", ");

/** Searches a place by its name. Nothing goes out before the button is pressed. */
function Search({ now, onChoose }: { now?: string; onChoose: (place: Place) => void }) {
  const [name, setName] = useState("");
  const [found, setFound] = useState<WirePlace[]>();
  const [said, setSaid] = useState("");
  /** The last search: what an older one finds is for another name. */
  const last = useRef(0);
  const isShort = name.trim().length < 2;

  const search = async () => {
    last.current += 1;
    const own = last.current;
    setSaid("");
    setFound(undefined);
    try {
      const answer = await ask(`/api/places?name=${encodeURIComponent(name)}`);
      const why = answer.ok ? "" : await whyNot(answer);
      const { places } = answer.ok ? ((await answer.json()) as WirePlaces) : { places: [] };
      if (own !== last.current) return;
      if (why) return setSaid(why);
      if (places.length === 0) setSaid("No matching location. Check the spelling.");
      setFound(places);
    } catch {
      if (own === last.current) setSaid(GONE);
    }
  };
  /** Enter searches, and never saves the form around it. */
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key !== "Enter" || event.nativeEvent.isComposing) return;
    event.preventDefault();
    if (!isShort) void search();
  };

  return (
    <>
      <Field label="Location" hint="Open-Meteo receives the location name to find matches.">
        <Text
          value={name}
          onChange={(event) => setName(event.target.value)}
          onKeyDown={onKeyDown}
          maxLength={120}
          placeholder={now}
        />
        <Button onClick={search} disabled={isShort}>
          Search
        </Button>
      </Field>
      {now && <p>Now: {now}</p>}
      {said && <Note kind="alert">{said}</Note>}
      {found && found.length > 0 && (
        <ul className={styles.places}>
          {found.map((place) => (
            <li key={`${place.latitude} ${place.longitude}`}>
              <button
                type="button"
                onClick={() => {
                  const { name, latitude, longitude, timezone } = place;
                  onChoose({ place: name, latitude, longitude, timezone });
                  setFound(undefined);
                }}
              >
                {called(place)}
              </button>
            </li>
          ))}
        </ul>
      )}
    </>
  );
}

/** Adds a connection, or changes the one that is given. */
export function ConnectionForm(props: {
  kind: WireConnectionKind;
  saved?: WireConnection;
  /** It is closed, with nothing saved. */
  onDone: () => void;
  /** `say`: what is left to do at the service. */
  onSaved: (say: string) => void;
  /** It is saved, said before that, and also when the form was closed in the meantime. */
  onKept?: () => void;
  /** What saving it does beside that. */
  note?: string;
  /** It is another one now, and the form stays. */
  onChange: () => void;
  /** It was removed. `say`: what is left to do at the service. */
  onGone: (say: string) => void;
  /** Signing in was started: it is saved, and the form is to be another one, if this one is still open by then. */
  onSignIn: (begun: Begun, isOpen: () => boolean) => Promise<void> | void;
  /** What the user has to do on the service's page now. */
  toDo?: WireSignIn;
  /** Why signing in couldn't be started. */
  wasSaid?: string;
}) {
  const { kind, saved, onDone, onSaved, onKept, onChange, onGone, onSignIn, wasSaid } = props;
  const toDo = useToDo(saved, props.toDo);
  const [said, setSaid] = useState(wasSaid ?? "");
  /** What is said is that the test went well. */
  const [isGood, setGood] = useState(false);
  /**
   * The certificate that the server showed when it was tried. It stays asked about: the answer goes along when this is saved. Null: another
   * address is typed, and nobody knows what is there.
   */
  const [tried, setTried] = useState<string | null>();
  const shown = tried === undefined ? saved?.shows : (tried ?? undefined);
  /** How often something was typed or chosen: a test says nothing of what came after it. */
  const changes = useRef(0);
  /** What it does now. */
  const [doing, setDoing] = useState<"trying" | "other">();
  const busy = doing !== undefined;
  /** The one that what is typed is a change to: the one the form was opened with, or what a sign-in made of that. */
  const [from, setFrom] = useState(saved);
  const version = from?.version;
  /** Somebody was asked to sign in since then. */
  const waited = useRef(false);
  const isOpen = useIsOpen();
  const [was] = useState(kind.place && saved ? (saved.fields as unknown as Place) : undefined);
  const [place, setPlace] = useState(was);
  /** The choices that were changed, as other fields can depend on them. */
  const [chosen, setChosen] = useState<Record<string, string>>({});
  const form = useRef<HTMLFormElement>(null);
  useLayoutEffect(() => {
    if (saved?.signIn) waited.current = true;
    if (!saved || !from || saved.version === from.version || !waited.current || !isSignedIn(from, saved)) return;
    waited.current = false;
    const field = form.current?.elements.namedItem(`field:${ACCOUNT}`);
    // What was typed there stays.
    if (field instanceof HTMLInputElement && field.value === String(from.fields[ACCOUNT] ?? ""))
      field.value = String(saved.fields[ACCOUNT] ?? "");
    setFrom(saved);
  }, [saved, from]);
  useUnsaved(FORM, () => place !== was || isTyped(form.current));
  const [removing, setRemoving] = useState(false);
  const button = useRef<HTMLButtonElement>(null);
  const own = `/api/connections/${saved?.id}`;
  const isLink = kind.address === "link";
  /** Without signing in there is nothing to save or to try. */
  const hasTokens = kind.signIn !== undefined && kind.signIn !== "account";
  const isMuted = useBeforeQuit(saved !== undefined && kind.signIn === "program") !== undefined;
  /** Somebody signed in before. */
  const wasIn = hasTokens && saved?.secrets.includes("access");

  /** Does one thing at a time, and says what came of it. An answer that comes when the form is closed does nothing. */
  const act = async (what: "trying" | "other", asked: Promise<Response>, then?: (left: string) => void) => {
    setDoing(what);
    setSaid("");
    const before = changes.current;
    let say = "";
    let works = false;
    let left = "";
    let isDone = false;
    try {
      const answer = await asked;
      isDone = answer.ok;
      if (!isDone) say = await whyNot(answer);
      else if (what === "trying") {
        const came = (await answer.json()) as WireTried;
        say = came.say;
        works = came.ok;
        if (before !== changes.current) [say, works] = ["You changed something during the test. Test again.", false];
        else if (came.certificate && isOpen.current) setTried(came.certificate);
      } else if (answer.status === 200) left = ((await answer.json()) as WireRemovedConnection).say;
    } catch {
      say = GONE;
    }
    if (!isOpen.current) return;
    setDoing(undefined);
    setSaid(say);
    setGood(works);
    if (isDone) then?.(left);
  };

  const save = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    const body = read(event.currentTarget, kind, place, saved);
    if (saved) body.version = version;
    const button = (event.nativeEvent as SubmitEvent).submitter;
    if (button?.getAttribute("name") === "sign-in") return void begin(body);
    const sent = saved ? send("PUT", own, body) : send("POST", "/api/connections", body);
    const kept = sent.then((answer) => {
      if (answer.ok) onKept?.();
      return answer;
    });
    void act("other", kept, onSaved);
  };
  const begin = async (body: WireTypedConnection) => {
    setDoing("other");
    setSaid("");
    const begun = await signIn(saved?.id, body).catch(() => GONE);
    if (!isOpen.current) return;
    const isBegun = typeof begun !== "string";
    if (isBegun) await onSignIn(begun, () => isOpen.current);
    if (!isOpen.current) return;
    setDoing(undefined);
    setSaid(isBegun ? (begun.said ?? "") : begun);
    setGood(false);
  };
  const attempt = (form: HTMLFormElement | null) => {
    if (!form) return;
    void act("trying", send("POST", "/api/connection-try", read(form, kind, place, saved)));
  };

  /** What went well was tried with what stood there before. */
  const changed = () => {
    changes.current += 1;
    if (isGood) setSaid("");
  };

  const about = kind.title === (saved?.title ?? kind.title) ? undefined : kind.title;
  return (
    <form
      ref={form}
      onSubmit={save}
      onChange={({ target }) => {
        if (!(target instanceof HTMLInputElement || target instanceof HTMLSelectElement)) return;
        const { name, value } = target;
        // A location that is looked for has none, and counts once it is chosen.
        if (name) changed();
        if (name === "address") setTried(null);
        if (!(target instanceof HTMLSelectElement)) return;
        setChosen((now) => choose(kind, now, name.replace("field:", ""), value));
      }}
      aria-label={saved?.title ?? kind.title}
    >
      <Details title={saved?.title ?? kind.title} about={about} onClose={() => leave(onDone, { whose: FORM })}>
        {(kind.about || kind.setup || kind.help) && (
          <Group>
            <div className={styles.about}>
              {kind.about && <p>{kind.about}</p>}
              {kind.setup && (
                <ol>
                  {kind.setup.map((step) => (
                    <li key={step}>{step}</li>
                  ))}
                </ol>
              )}
              {kind.copy && <Copied text={kind.copy} />}
              {kind.help && (
                <p>
                  <a href={kind.help} target="_blank" rel="noreferrer">
                    Read more
                  </a>
                </p>
              )}
            </div>
          </Group>
        )}
        <Group>
          {/* What is on its way was read already: what would be typed now goes nowhere. */}
          <fieldset className={styles.fields} disabled={doing === "other"}>
            {kind.place ? (
              <Search
                now={place?.place}
                onChoose={(place) => {
                  changed();
                  setPlace(place);
                }}
              />
            ) : (
              <Field label="Name">
                <Text name="title" defaultValue={saved?.title} placeholder={kind.title} maxLength={60} />
              </Field>
            )}
            {kind.address && (
              <Field label={isLink ? "Link" : "Address"} hint={isLink && KEPT}>
                <Text
                  name="address"
                  type={isLink ? "password" : "text"}
                  defaultValue={isLink ? undefined : (shortened(saved?.address) ?? kind.default)}
                  placeholder={isLink && saved && !isLost(saved, "address") ? "Kept" : kind.example}
                  maxLength={2000}
                  autoComplete={isLink ? "new-password" : "off"}
                />
              </Field>
            )}
            {askedOf(kind, (id) => chosen[id] ?? before(kind, saved, id)).map((field) =>
              kind.place && field.id === "place" ? null : <Filled key={field.id} field={field} saved={saved} />,
            )}
            {shown && <Certificate key={shown} shown={shown} before={saved?.certificate} />}
          </fieldset>
          {kind.to && <p className={styles.about}>What you fill in is sent to {kind.to}, and nowhere else.</p>}
        </Group>
        <Group>
          {toDo && <ToDo toDo={toDo} />}
          {isMuted && <Note kind="alert">{UNMUTES}</Note>}
          {props.note && <Note>{props.note}</Note>}
          {doing === "trying" && <Note kind="status">Testing…</Note>}
          {said && (
            <Note kind="alert" works={isGood}>
              {said}
            </Note>
          )}
          {!busy && saved && saved.version !== version && (
            <Note kind="alert">Changed elsewhere. Close and reopen to see the latest version.</Note>
          )}
          <Buttons>
            {(!hasTokens || saved) && (
              <Button kind={kind.signIn ? "plain" : "main"} type="submit" disabled={busy}>
                Save
              </Button>
            )}
            {kind.signIn && (
              <Button kind="main" type="submit" name="sign-in" disabled={busy}>
                {wasIn ? "Sign in again" : "Sign in"}
              </Button>
            )}
            {!hasTokens && !kind.decks && (
              <Button disabled={busy} onClick={(event) => attempt(event.currentTarget.form)}>
                Test
              </Button>
            )}
          </Buttons>
          {wasIn && kind.signIn === "browser" && (
            <p className={styles.about}>To use another account, remove this connection first.</p>
          )}
        </Group>
        {saved && (
          <Group>
            <Buttons>
              <Button
                disabled={busy}
                onClick={() => act("other", send("PUT", `${own}/off`, { off: saved.state !== "off" }), onChange)}
              >
                {saved.state === "off" ? "Turn on" : "Turn off"}
              </Button>
              {!removing && (
                <Button ref={button} kind="bad" disabled={busy} onClick={() => setRemoving(true)}>
                  Remove
                </Button>
              )}
            </Buttons>
            {removing && (
              <RemoveQuestion
                connection={saved}
                kind={kind}
                by={button}
                onKeep={() => setRemoving(false)}
                onGone={onGone}
              />
            )}
          </Group>
        )}
      </Details>
    </form>
  );
}

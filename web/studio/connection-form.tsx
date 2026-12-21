import { type FormEvent, type KeyboardEvent, useEffect, useRef, useState } from "react";
import type {
  ConnectionField,
  WireConnection,
  WireConnectionKind,
  WirePlace,
  WirePlaces,
  WireSignIn,
  WireTried,
  WireTypedConnection,
} from "../formats/types.ts";
import { ask, send, whyNot } from "./server.ts";
import { type Begun, signIn, ToDo, useToDo } from "./sign-in.tsx";

/** What sealing does, and what it doesn't. */
const KEPT = "Kept encrypted for your Windows user. Other programs you run could still open it.";
const GONE = "The server doesn't answer.";

/** Whether a secret is asked for again. What was kept for it is no good any more. */
const isLost = (saved: WireConnection | undefined, id: string) => saved?.state === "key" && saved.secrets.includes(id);

function Field({ field, saved }: { field: ConnectionField; saved?: WireConnection }) {
  const { id, title } = field;
  const now = saved?.fields[id] ?? ("default" in field ? field.default : undefined);
  const own = { id: `field:${id}`, name: `field:${id}` };
  const input = () => {
    switch (field.type) {
      case "secret": {
        const kept = saved?.secrets.includes(id) && !isLost(saved, id);
        return <input {...own} type="password" autoComplete="new-password" placeholder={kept ? "Kept" : ""} />;
      }
      case "switch":
        return <input {...own} type="checkbox" defaultChecked={now === true} />;
      case "choice":
        return (
          <select {...own} defaultValue={String(now)}>
            {field.options.map((option) => (
              <option key={option.value} value={option.value}>
                {option.title}
              </option>
            ))}
          </select>
        );
      case "number":
        return <input {...own} type="number" step="any" min={field.min} max={field.max} defaultValue={now as number} />;
      case "words":
        return <input {...own} defaultValue={((now as string[]) ?? []).join(", ")} />;
      default:
        return <input {...own} defaultValue={(now as string) ?? ""} maxLength={300} autoComplete="off" />;
    }
  };
  return (
    <p>
      <label htmlFor={own.id}>{title}</label> {input()} {field.hint} {field.type === "secret" && KEPT}
    </p>
  );
}

/** A server at home signs its own certificate. The user can take that one, once the server says the same fingerprint. */
function Certificate({ shown, before }: { shown: string; before?: string }) {
  return (
    <fieldset>
      <legend>
        {before
          ? "This server shows another certificate than the one you accepted."
          : "This server shows a certificate that nobody vouches for."}
      </legend>
      <p>
        That is usual for a server at home. Its SHA-256 fingerprint is <code>{fingerprint(shown)}</code>
      </p>
      <p>Compare it with what the server itself says. If it isn't the same, somebody else may be answering.</p>
      <label>
        <input type="checkbox" name="certificate" value={shown} /> It is the same. Accept this certificate, and no
        other.
      </label>
    </fieldset>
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
  for (const field of kind.fields) {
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
      if (places.length === 0) setSaid("There is no place with this name.");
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
      <p>
        <label>
          Place{" "}
          <input
            value={name}
            onChange={(event) => setName(event.target.value)}
            onKeyDown={onKeyDown}
            maxLength={120}
            autoComplete="off"
          />
        </label>{" "}
        <button type="button" onClick={search} disabled={isShort}>
          Search
        </button>{" "}
        {now && `Now: ${now}`}
      </p>
      <p>The name is sent to Open-Meteo to find it.</p>
      {said && <p role="alert">{said}</p>}
      <ul>
        {found?.map((place) => (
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
    </>
  );
}

/** Adds a connection, or changes the one that is given. */
export function ConnectionForm(props: {
  kind: WireConnectionKind;
  saved?: WireConnection;
  onDone: () => void;
  /** It is another one now, and the form stays. */
  onChange: () => void;
  onRemove: () => void;
  /** Signing in was started: it is saved, and the form is to be another one. */
  onSignIn: (begun: Begun) => void;
  /** What the user has to do on the service's page now. */
  toDo?: WireSignIn;
  /** Why signing in couldn't be started. */
  wasSaid?: string;
}) {
  const { kind, saved, onDone, onChange, onRemove, onSignIn, wasSaid } = props;
  const toDo = useToDo(saved, props.toDo);
  const [said, setSaid] = useState(wasSaid ?? "");
  /** The certificate that the server showed when it was tried. It stays asked about: the answer goes along when this is saved. */
  const [tried, setTried] = useState<string>();
  const shown = tried ?? saved?.shows;
  /** What it does now. */
  const [doing, setDoing] = useState<"trying" | "other">();
  const busy = doing !== undefined;
  /** The one the form was opened with. */
  const [version] = useState(saved?.version);
  const isOpen = useRef(false);
  useEffect(() => {
    isOpen.current = true;
    return () => {
      isOpen.current = false;
    };
  }, []);
  const [place, setPlace] = useState(kind.place && saved ? (saved.fields as unknown as Place) : undefined);
  const own = `/api/connections/${saved?.id}`;
  const isLink = kind.address === "link";
  /** Without signing in there is nothing to save or to try. */
  const hasTokens = kind.signIn === "code" || kind.signIn === "browser";
  /** Somebody signed in before. */
  const wasIn = hasTokens && saved?.secrets.includes("access");

  /** Does one thing at a time, and says what came of it. An answer that comes when the form is closed does nothing. */
  const act = async (what: "trying" | "other", asked: Promise<Response>, then?: () => void) => {
    setDoing(what);
    setSaid("");
    let say = "";
    let isDone = false;
    try {
      const answer = await asked;
      isDone = answer.ok;
      if (!isDone) say = await whyNot(answer);
      else if (what === "trying") {
        const came = (await answer.json()) as WireTried;
        say = came.say;
        if (came.certificate && isOpen.current) setTried(came.certificate);
      }
    } catch {
      say = GONE;
    }
    if (!isOpen.current) return;
    setDoing(undefined);
    setSaid(say);
    if (isDone) then?.();
  };

  const save = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    const body = read(event.currentTarget, kind, place, saved);
    if (saved) body.version = version;
    const button = (event.nativeEvent as SubmitEvent).submitter;
    if (button?.getAttribute("name") === "sign-in") return void begin(body);
    void act("other", saved ? send("PUT", own, body) : send("POST", "/api/connections", body), onDone);
  };
  const begin = async (body: WireTypedConnection) => {
    setDoing("other");
    setSaid("");
    const begun = await signIn(saved?.id, body).catch(() => GONE);
    if (!isOpen.current) return;
    if (typeof begun !== "string") return onSignIn(begun);
    setDoing(undefined);
    setSaid(begun);
  };
  const attempt = (form: HTMLFormElement | null) => {
    if (!form) return;
    void act("trying", send("POST", "/api/connection-try", read(form, kind, place, saved)));
  };

  return (
    <form onSubmit={save} aria-label={saved?.title ?? kind.title}>
      <h3>{saved?.title ?? kind.title}</h3>
      {kind.about && <p>{kind.about}</p>}
      {kind.setup && (
        <ol>
          {kind.setup.map((step) => (
            <li key={step}>{step}</li>
          ))}
        </ol>
      )}
      {kind.help && (
        <p>
          <a href={kind.help} target="_blank" rel="noreferrer">
            Read more
          </a>
        </p>
      )}
      {kind.to && <p>What you fill in is sent to {kind.to}, and nowhere else.</p>}
      {kind.place ? (
        <Search now={place?.place} onChoose={setPlace} />
      ) : (
        <p>
          <label>
            Name{" "}
            <input
              name="title"
              defaultValue={saved?.title}
              placeholder={kind.title}
              maxLength={60}
              autoComplete="off"
            />
          </label>
        </p>
      )}
      {kind.address && (
        <p>
          <label>
            {isLink ? "Link" : "Address"}{" "}
            <input
              name="address"
              type={isLink ? "password" : "text"}
              defaultValue={isLink ? undefined : (saved?.address ?? kind.default)}
              placeholder={isLink && saved && !isLost(saved, "address") ? "Kept" : kind.example}
              maxLength={2000}
              autoComplete={isLink ? "new-password" : "off"}
            />
          </label>{" "}
          {isLink && KEPT}
        </p>
      )}
      {kind.fields.map((field) =>
        kind.place && field.id === "place" ? null : <Field key={field.id} field={field} saved={saved} />,
      )}
      {shown && <Certificate key={shown} shown={shown} before={saved?.certificate} />}
      {(!hasTokens || saved) && (
        <button type="submit" disabled={busy}>
          Save
        </button>
      )}{" "}
      {kind.signIn && (
        <button type="submit" name="sign-in" disabled={busy}>
          {wasIn ? "Sign in again" : "Sign in"}
        </button>
      )}{" "}
      {wasIn && kind.signIn === "browser" && "To use another account, remove this connection first."}{" "}
      {!hasTokens && !kind.decks && (
        <button type="button" disabled={busy} onClick={(event) => attempt(event.currentTarget.form)}>
          Try
        </button>
      )}{" "}
      {saved && (
        <>
          <button
            type="button"
            disabled={busy}
            onClick={() => act("other", send("PUT", `${own}/off`, { off: saved.state !== "off" }), onChange)}
          >
            {saved.state === "off" ? "Turn on" : "Turn off"}
          </button>{" "}
          <button type="button" disabled={busy} onClick={onRemove}>
            Remove
          </button>{" "}
        </>
      )}
      <button type="button" onClick={onDone}>
        Close
      </button>
      {toDo && <ToDo toDo={toDo} />}
      {doing === "trying" && <p role="status">Trying…</p>}
      {said && <p role="alert">{said}</p>}
      {!busy && saved && saved.version !== version && (
        <p role="alert">This was changed somewhere else in the meantime. Close it and open it again.</p>
      )}
    </form>
  );
}

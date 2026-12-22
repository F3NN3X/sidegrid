import { type FormEvent, useEffect, useRef, useState } from "react";
import type {
  Settings,
  WireSensorProgram,
  WireSensorPrograms,
  WireSensorTry,
  WireSourceState,
  WireTried,
} from "../../formats/types.ts";
import { Button, Buttons } from "../../ui/button.tsx";
import { Details, Group } from "../../ui/details.tsx";
import { Field, Text } from "../../ui/field.tsx";
import { Note } from "../../ui/note.tsx";
import { Row, Rows } from "../../ui/rows.tsx";
import { orNone, put } from "../files/fields.ts";
import { troubleOf } from "../files/trouble.ts";
import { useFile } from "../files/use.ts";
import { say } from "../frame/messages.tsx";
import { isTyped, leave, useUnsaved } from "../frame/unsaved.tsx";
import { theLive } from "../live.ts";
import { ask, send, whyNot } from "../server.ts";
import part from "./part.module.css";
import styles from "./sensors.module.css";

/** What is typed for them, among what isn't saved. */
export const FORM = "sensors";
const SOME = "A sensor program";
const GONE = "The server doesn't answer.";
const NO_ADDRESS = "Write where the program is, such as 192.168.1.20:39210, and nothing else.";

const addressIn = (doc: Settings | undefined) => doc?.network?.data?.address;
/** Without one Sidegrid looks for a program on this PC by itself. */
const withAddress = (doc: Settings, address: string | undefined): Settings =>
  put(doc, "network", orNone(put(doc.network ?? {}, "data", address ? { address } : undefined)));

/** As it is shown: without what every address begins with. */
const short = (address: string) => address.replace(/^http:\/\//, "");

/** What was typed as an address. Undefined when it is none, or has something in it that is no part of where a program is. */
export function addressOf(typed: string): string | undefined {
  const text = typed.trim();
  const whole = /^[a-z][a-z0-9+.-]*:\/\//i.test(text) ? text : `http://${text}`;
  const url = URL.canParse(whole) ? new URL(whole) : undefined;
  if (!url || !/^https?:$/.test(url.protocol) || /[\s@?#]/.test(text)) return undefined;
  return `${url.origin}${url.pathname.replace(/(\/api(\/sensors)?)?\/*$/, "")}`;
}

/** Said only once it is so: what isn't saved stays as it was, and why is said beside it. */
async function save(file: ReturnType<typeof useFile<"settings">>["file"], address: string | undefined, words: string) {
  file.change((doc) => withAddress(doc, address));
  if (await file.flush()) say(words);
}

const no = (say: string) => ({ ok: false, say });

/** The programs that answer now, asked again whenever `when` is another one. */
function usePrograms(when: string): WireSensorProgram[] | undefined {
  const [programs, setPrograms] = useState<WireSensorProgram[]>();
  // biome-ignore lint/correctness/useExhaustiveDependencies: it is asked again for each.
  useEffect(() => {
    let isOver = false;
    const read = async () => {
      const answer = await ask("/api/sensor-programs");
      if (!answer.ok || isOver) return;
      setPrograms(((await answer.json()) as WireSensorPrograms).programs);
    };
    // How the source is doing is known without it.
    read().catch(() => {});
    return () => {
      isOver = true;
    };
  }, [when]);
  return programs;
}

/** Whether there is a list of batteries. Undefined: nobody has said. */
function useBatteries(): boolean | undefined {
  const [has, setHas] = useState<boolean>();
  useEffect(() => theLive().listen("batteries", (_, value) => setHas(value !== null)), []);
  return has;
}

interface Props {
  state: WireSourceState | undefined;
  /** How many readings there are. */
  count: number;
  isOpen: boolean;
  onOpen: () => void;
}

/** Which program the sensors of the PC come from, and what helps when there is none. */
export function Sensors({ state, count, isOpen, onOpen }: Props) {
  const { file, ...settings } = useFile("settings");
  const chosen = addressIn(settings.doc);
  const programs = usePrograms(`${state?.state} ${state?.code} ${chosen}`) ?? [];
  const hasBatteries = useBatteries();
  const isRead = state?.state === "ok";
  /** Nothing was found on this PC: it is most likely not running yet. */
  const isNone = state?.state === "stopped" && state.code === "not-found" && !chosen;
  const main = programs.find((one) => one.main);
  const extra = programs.filter((one) => one.answers && !one.main);
  const trouble = troubleOf(settings);
  const button = (
    <Button aria-label="Change where the sensors come from" onClick={onOpen}>
      {isRead || chosen ? "Change" : "Give an address"}
    </Button>
  );
  const makeMain = ({ address, title = SOME }: WireSensorProgram) =>
    void save(file, address, `${title} is the main one now.`);
  /** Without the address, which the server says to nobody. */
  const why = state?.say && (chosen ? `${state.say} The address is ${short(chosen)}.` : state.say);
  const isRustPanel = main?.title?.startsWith("Rust Panel") ?? false;
  return (
    <section aria-label="Sensors of this PC">
      <h2>Sensors of this PC</h2>
      <p className={part.lead}>
        Processor, graphics card, memory, drives, fans, games and batteries. They come from Rust Panel or InfoPanel.
      </p>
      {trouble && <Note kind="alert">{trouble}</Note>}
      <Rows label="Sensor programs">
        {isRead ? (
          <Row
            state="ok"
            title={main?.title ?? SOME}
            about={
              <>
                {`The main one: widgets show what it says. ${count} readings`}
                {main && ` from ${short(main.address)}`}.{state.note && ` ${state.note}`}
              </>
            }
            on={isOpen}
            actions={button}
          />
        ) : (
          <Row
            state={state?.state === "stopped" ? "bad" : "none"}
            title={state?.state === "stopped" ? "No sensors yet" : "Looking for the sensors…"}
            about={isNone ? "Neither Rust Panel nor InfoPanel answers on this PC." : why}
            on={isOpen}
            actions={button}
          >
            {isNone && (
              <ol className={styles.steps}>
                <li>Start Rust Panel or InfoPanel on this PC.</li>
                <li>Turn on its Data API, in its settings.</li>
                <li>Wait a moment. Sidegrid finds it by itself, and the values are here.</li>
              </ol>
            )}
          </Row>
        )}
        {extra.map((one) => (
          <Row
            key={one.address}
            state="none"
            title={one.title ?? SOME}
            about={`Extra: it answers too, at ${short(one.address)}, and only the main one is read.`}
            actions={
              <Button
                aria-label={`Make ${one.title ?? SOME} the main one`}
                disabled={!settings.doc || settings.is === "broken"}
                onClick={() => makeMain(one)}
              >
                Make it the main one
              </Button>
            }
          />
        ))}
        {isRead && hasBatteries === false && (
          <Row
            state="none"
            title="Batteries"
            about={
              isRustPanel
                ? "How full your mouse, keyboard or headset is comes from Rust Panel's Battery plugin. Install it in Rust Panel."
                : "How full your mouse, keyboard or headset is comes only from Rust Panel, with its Battery plugin."
            }
          />
        )}
      </Rows>
    </section>
  );
}

/** Where the sensors come from: found on this PC, or at an address. */
export function SensorForm({ onDone }: { onDone: () => void }) {
  const { file, ...settings } = useFile("settings");
  const now = addressIn(settings.doc);
  const form = useRef<HTMLFormElement>(null);
  const [said, setSaid] = useState<Pick<WireTried, "ok" | "say">>();
  const [isTrying, setTrying] = useState(false);
  useUnsaved(FORM, () => isTyped(form.current));
  const typed = () => String(new FormData(form.current ?? undefined).get("address") ?? "").trim();

  const attempt = async () => {
    const address = addressOf(typed());
    if (!address) return setSaid(no(NO_ADDRESS));
    setTrying(true);
    setSaid(undefined);
    try {
      const answer = await send("POST", "/api/sensor-try", { address } satisfies WireSensorTry);
      setSaid(answer.ok ? ((await answer.json()) as WireTried) : no(await whyNot(answer)));
    } catch {
      setSaid(no(GONE));
    }
    setTrying(false);
  };
  const onSubmit = (event: FormEvent) => {
    event.preventDefault();
    const address = typed() ? addressOf(typed()) : undefined;
    if (typed() && !address) return setSaid(no(NO_ADDRESS));
    const words = address
      ? `The sensors come from ${short(address)} now.`
      : "Sidegrid looks for the sensors on this PC.";
    void save(file, address, words);
    onDone();
  };
  return (
    <form ref={form} onSubmit={onSubmit} aria-label="Sensors of this PC">
      <Details
        title="Sensors of this PC"
        about="Which program is the main one"
        onClose={() => leave(onDone, { whose: FORM })}
      >
        <Group>
          <p className={styles.about}>
            Left empty, Sidegrid takes the first that answers on this PC: Rust Panel, then InfoPanel. Give an address
            when the program runs on another PC, or when both run here and you want the other one.
          </p>
          {settings.doc && (
            <Field label="Address" hint="Another PC has to allow it in the program's settings and in its firewall.">
              <Text name="address" defaultValue={now} placeholder="Found by itself" maxLength={300} />
            </Field>
          )}
          {isTrying && <Note kind="status">Trying…</Note>}
          {said && <Note kind={said.ok ? "status" : "alert"}>{said.say}</Note>}
          <Buttons>
            <Button kind="main" type="submit" disabled={!settings.doc}>
              Save
            </Button>
            <Button disabled={isTrying} onClick={attempt}>
              Try
            </Button>
          </Buttons>
        </Group>
      </Details>
    </form>
  );
}

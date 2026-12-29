import { type FormEvent, useEffect, useRef, useState } from "react";
import type {
  WireConnection,
  WireConnectionKind,
  WireError,
  WireRustPanel,
  WireRustPanelAt,
  WireSensorTry,
  WireTried,
} from "../../../formats/types.ts";
import { Button, Buttons } from "../../../ui/button.tsx";
import { Details, Group } from "../../../ui/details.tsx";
import { Field, Text } from "../../../ui/field.tsx";
import { Note } from "../../../ui/note.tsx";
import { Segments } from "../../../ui/segments.tsx";
import { addressIn, addressOf, INFOPANEL, NO_ADDRESS, RUST_PANEL, withAddress } from "../../files/sensor-address.ts";
import { troubleOf } from "../../files/trouble.ts";
import { useFile } from "../../files/use.ts";
import { say } from "../../frame/messages.tsx";
import { isTyped, leave, useUnsaved } from "../../frame/unsaved.tsx";
import { send, whyNot } from "../../server.ts";
import { ConnectionForm } from "../connection/form.tsx";
import { isFar, PAIR, type Which } from "./how.ts";
import { choose, saidOf, useKept } from "./programs.ts";
import styles from "./sensors.module.css";
import { SENSORS, useStates } from "./states.ts";

/** What is typed for Rust Panel, among what isn't saved. */
const FORM = "sensors";
const GONE = "Server not responding. Check that Sidegrid is running.";
const NOT_SAVED = "Server not responding. Changes weren't saved. Try again.";
const no = (say: string) => ({ ok: false, say });

/** The form of one of the two that is open. */
export interface OpenForm {
  of: Which;
  /** It was chosen, and has to be connected first: the choice counts once that is saved. */
  chooses?: boolean;
}

interface Props {
  open: OpenForm;
  connections: readonly WireConnection[];
  kinds: readonly WireConnectionKind[];
  onDone: () => void;
  /** What is connected is another now. `say`: what is left to do there. */
  onChange: (say?: string) => void;
}

/** Where one of the two programs is, or how it is connected. */
export function SensorForm({ open, connections, kinds, onDone, onChange }: Props) {
  const { file, ...settings } = useFile("settings");
  /** What was chosen when it was opened. */
  const [before] = useState(addressIn(settings.doc));
  const saved = connections.find((one) => one.for === open.of);
  const kind = kinds.find((one) => one.for === open.of);
  if (open.of === "rust-panel") return <RustPanelForm onDone={onDone} />;
  if (!kind) return null;
  const done = (say?: string) => {
    onDone();
    onChange(say);
  };
  return (
    <ConnectionForm
      kind={kind}
      saved={saved}
      note={open.chooses ? "Once this is saved, the sensors come from InfoPanel 2." : undefined}
      onDone={done}
      // What was chosen in the meantime stays.
      onKept={() => open.chooses && addressIn(file.state().doc) === before && void choose(file, INFOPANEL)}
      onSaved={done}
      onChange={onChange}
      onGone={done}
      onSignIn={() => {}}
    />
  );
}

type Where = "here" | "far";
const WHERE = [
  { value: "here", title: "This PC" },
  { value: "far", title: "Another PC" },
] as const;

/** Rust Panel, on this PC or at an address. What is saved here is what the sensors come from. */
export function RustPanelForm({ onDone }: { onDone: () => void }) {
  const kept = useKept();
  return kept && <Filled kept={kept} onDone={onDone} />;
}

function Filled({ kept, onDone }: { kept: WireRustPanel; onDone: () => void }) {
  const { file, ...settings } = useFile("settings");
  const state = useStates()[SENSORS];
  const now = addressIn(settings.doc);
  /** Where it is, or was before another program was chosen. */
  const far = isFar(now) ? now : now === RUST_PANEL ? undefined : kept.address;
  const form = useRef<HTMLFormElement>(null);
  const [before] = useState<Where>(far ? "far" : "here");
  /** Rust Panel there wants a code. */
  const [pairs, setPairs] = useState(isFar(now) && state?.state === "stopped" && state.code === PAIR);
  const [where, setWhere] = useState(before);
  const [said, setSaid] = useState<Pick<WireTried, "ok" | "say">>();
  const [doing, setDoing] = useState<"trying" | "saving">();
  /** What is being saved can still be lost, though it is what the settings here say by then. */
  const isSaving = useRef(false);
  const isOpen = useRef(false);
  useEffect(() => {
    isOpen.current = true;
    return () => {
      isOpen.current = false;
    };
  }, []);
  useUnsaved(FORM, () => isSaving.current || where !== before || isTyped(form.current));
  /** Undefined: what is typed is no address of it. */
  const typed = () => {
    if (where === "here") return RUST_PANEL;
    const address = addressOf(String(new FormData(form.current ?? undefined).get("address") ?? ""));
    return address === INFOPANEL ? undefined : address;
  };

  const attempt = async () => {
    const address = typed();
    if (!address) return setSaid(no(NO_ADDRESS));
    setDoing("trying");
    setSaid(undefined);
    try {
      const answer = await send("POST", "/api/sensor-try", { address } satisfies WireSensorTry);
      const tried: WireTried = answer.ok ? await answer.json() : no(await whyNot(answer));
      if (tried.pairs) setPairs(true);
      setSaid(tried);
    } catch {
      setSaid(no(GONE));
    }
    setDoing(undefined);
  };
  /** Has the server get a key for the code, and keep the address. Why it couldn't, or nothing. */
  const letIn = async (address: string): Promise<string | undefined> => {
    const code = String(new FormData(form.current ?? undefined).get("code") ?? "").trim();
    try {
      const body: WireRustPanelAt = { address, code: code || undefined };
      const answer = await send("PUT", "/api/rust-panel", body);
      if (answer.ok) return undefined;
      const { error } = (await answer.json()) as WireError;
      if (error.code === PAIR) setPairs(true);
      return error.say;
    } catch {
      return NOT_SAVED;
    }
  };
  /** The form is there until it is saved. What can't be isn't tried again behind it: the user sees it here, and can. */
  const onSubmit = async (event: FormEvent) => {
    event.preventDefault();
    const address = typed();
    if (!address) return setSaid(no(NO_ADDRESS));
    setSaid(undefined);
    setDoing("saving");
    isSaving.current = true;
    const why = where === "far" ? await letIn(address) : undefined;
    if (why) {
      isSaving.current = false;
      setDoing(undefined);
      return setSaid(no(why));
    }
    const made = file.change((doc) => withAddress(doc, address));
    const isSaved = await made.save();
    isSaving.current = false;
    if (isSaved) {
      say(saidOf(address, now, kept));
      if (isOpen.current) onDone();
      return;
    }
    const state = file.state();
    made.takeBack();
    setDoing(undefined);
    setSaid(no(state.is === "gone" ? NOT_SAVED : (troubleOf(state) ?? "Can't save right now. Try again.")));
  };
  return (
    <form ref={form} onSubmit={onSubmit} onChange={() => said?.ok && setSaid(undefined)} aria-label="Rust Panel">
      <Details title="Rust Panel" about="PC sensors" onClose={() => leave(onDone, { whose: FORM })}>
        <Group>
          <p className={styles.about}>
            Rust Panel has to run there, with the Data API on in its settings. Once this is saved, the sensors come from
            it.
          </p>
          <Field label="Host">
            <Segments options={WHERE} value={where} onValue={setWhere} />
          </Field>
          {where === "far" && settings.doc && (
            <Field
              label="Address"
              hint="The other PC has to allow it, in Rust Panel's settings and in its firewall. The readings travel unencrypted, so only in your own network."
            >
              <Text name="address" defaultValue={far} placeholder="192.168.1.20:39210" maxLength={300} />
            </Field>
          )}
          {where === "far" && pairs && settings.doc && (
            <Field
              label="Code"
              hint="The six-letter code from Rust Panel on the other PC: in its settings, open Data API and select “Let a PC in”. It works once, for five minutes."
            >
              <Text name="code" maxLength={20} />
            </Field>
          )}
          {doing && <Note kind="status">{doing === "trying" ? "Testing…" : "Saving…"}</Note>}
          {said && (
            <Note kind={said.ok ? "status" : "alert"} works={said.ok}>
              {said.say}
            </Note>
          )}
          <Buttons>
            <Button kind="main" type="submit" disabled={!settings.doc || doing !== undefined}>
              Save
            </Button>
            <Button disabled={doing !== undefined} onClick={attempt}>
              Test
            </Button>
          </Buttons>
        </Group>
      </Details>
    </form>
  );
}

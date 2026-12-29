import { useEffect, useRef, useState } from "react";
import type { WireMarketUpdate, WirePackage, WirePackageNeed, WireUses } from "../../../formats/types.ts";
import { Ask } from "../../../ui/ask.tsx";
import { Button } from "../../../ui/button.tsx";
import type { State } from "../../../ui/dot.tsx";
import { Note } from "../../../ui/note.tsx";
import { Tick } from "../../../ui/switch.tsx";
import { Uses } from "../../draw/uses.tsx";
import { SendDialog } from "../../frame/export/file-menu.tsx";
import { Inside } from "../../frame/open/inside.tsx";
import { MayList } from "../../frame/open/package-question.tsx";
import { ask as askServer } from "../../server.ts";
import { Rights } from "../rights.tsx";
import { Looks } from "./looks.tsx";
import styles from "./package.module.css";

const DOTS: Record<WirePackage["state"], State> = {
  ok: "ok",
  missing: "bad",
  changed: "warn",
  pulled: "bad",
  unvouched: "bad",
  unknown: "none",
};
const LACKS: Record<Exclude<WirePackageNeed["state"], "ok">, string> = {
  missing: "which isn't installed",
  older: "and the one that is installed is older",
  changed: "which can't be used now",
};

export interface WholeProps {
  own: WirePackage;
  /** Its pictures on Themely, when it is there. */
  pictures: readonly string[] | undefined;
  /** Something goes on with one of them. */
  busy: boolean;
  /** Shows what is in it now, after its files were changed. */
  onLook: () => void;
  onUpdate: () => void;
  /** What the button for the one on Themely says, when that can be installed instead of this. */
  newer?: string;
  onNewer?: () => void;
  /** Why there is no newer version of one that costs something. */
  paid?: string;
  /** How it stands to what is on Themely. Undefined: nobody knows, or it is from nobody. */
  update: WireMarketUpdate | undefined;
  /** Tries again to update it by itself. Undefined: that goes on already. */
  onAgain: (() => void) | undefined;
  /** Its screens are looked at, to make copies of them. */
  onScreens: () => void;
  /** `data`: what it kept goes too. */
  onRemove: (data: boolean) => Promise<unknown>;
  /** Something is asked or open in it, which would be gone if it was drawn in another place. */
  onUse?: (isUsed: boolean) => void;
}

/** Undefined until it is known, and null when nobody can say. */
function useUses(id: string, isAsked: boolean) {
  const [uses, setUses] = useState<WireUses | null>();
  useEffect(() => {
    if (!isAsked) return;
    let isOver = false;
    askServer(`/api/packages/${id}/uses`)
      .then(async (answer) => (answer.ok ? ((await answer.json()) as WireUses) : null))
      .catch(() => null)
      .then((told) => isOver || setUses(told));
    return () => {
      isOver = true;
    };
  }, [id, isAsked]);
  return uses;
}

function UsedBy({ told }: { told: WireUses | null | undefined }) {
  if (told === undefined) return <p>One moment</p>;
  if (told === null) return <p>Can't check usage right now. Try again.</p>;
  return (
    <>
      {told.uses.length > 0 ? <Uses uses={told.uses} open /> : <p>Not in use.</p>}
      {told.unsure.length > 0 && (
        <>
          <p>Couldn't check usage in these items.</p>
          <Uses uses={told.unsure} />
        </>
      )}
    </>
  );
}

/** All there is of one that is installed: what is in it, what it needs and may do, what uses it, and removing it. */
export function useWhole({
  own,
  pictures,
  busy,
  onLook,
  onUpdate,
  newer,
  onNewer,
  paid,
  update,
  onAgain,
  onScreens,
  onRemove,
  onUse,
}: WholeProps) {
  const [asked, setAsked] = useState(false);
  const [isOpen, setOpen] = useState(false);
  const [data, setData] = useState(false);
  const [isSending, setSending] = useState(false);
  const button = useRef<HTMLButtonElement>(null);
  const uses = useUses(own.id, asked || isOpen);
  const isUsed = asked || isOpen || isSending;
  // biome-ignore lint/correctness/useExhaustiveDependencies: when that begins and when it ends.
  useEffect(() => {
    if (!isUsed) return;
    onUse?.(true);
    return () => onUse?.(false);
  }, [isUsed]);
  const remove = async () => {
    await onRemove(data);
    setAsked(false);
  };
  const ask = () => {
    setData(false);
    setAsked(true);
  };
  const lacks = own.needs.filter((one) => one.state !== "ok");
  const screens = own.inside?.screens.length ?? 0;
  const isInstalled = own.state !== "unknown";
  const state: State = own.state === "ok" && lacks.length > 0 ? "warn" : DOTS[own.state];
  const actions = !asked && (
    <>
      {screens > 0 && own.state === "ok" && (
        <Button aria-label={`Use the screens of ${own.title}`} onClick={onScreens}>
          {screens === 1 ? "Use its screen" : "Use its screens"}
        </Button>
      )}
      {newer && (
        <Button kind="main" aria-label={`${newer}: ${own.title}`} disabled={busy} onClick={onNewer}>
          {newer}
        </Button>
      )}
      {isInstalled && !newer && (
        <Button aria-label={`Update ${own.title}`} disabled={busy} onClick={onUpdate}>
          Update from a file
        </Button>
      )}
      {own.sends && own.state === "ok" && (
        <Button aria-label={`Send ${own.title} to Themely`} onClick={() => setSending(true)}>
          Send to Themely…
        </Button>
      )}
      <Button ref={button} data-remove={own.id} aria-label={`Remove ${own.title}`} onClick={ask}>
        Remove
      </Button>
    </>
  );
  const question = asked && (
    <Ask by={button} yes="Remove" busy={busy} onYes={remove} onNo={() => setAsked(false)}>
      <p>Remove {own.title}?</p>
      {uses && uses.uses.length > 0 && (
        <p>Items using this package keep their settings but appear blank until you reinstall it.</p>
      )}
      {screens > 0 && <p>Your screen copies stay available.</p>}
      {own.kept && (
        <Tick checked={data} onChange={(event) => setData(event.target.checked)}>
          Also delete package data, connections and saved keys
        </Tick>
      )}
    </Ask>
  );
  const more = (
    <>
      {isSending && <SendDialog thing={{ kind: "package", name: own.id }} onClose={() => setSending(false)} />}
      {own.say && <p>{own.say}</p>}
      {paid && update?.state !== "account" && <p>{paid}</p>}
      {update?.say && update.state !== "unbought" && !(own.state === "changed" && update.state === "changed") && (
        <p>{update.version ? `Version ${update.version} available. ${update.say}` : update.say}</p>
      )}
      {update?.state === "failed" && update.version && (
        <div>
          <Button aria-label={`Retry update for ${own.title}`} disabled={!onAgain} onClick={onAgain}>
            Try again
          </Button>
        </div>
      )}
      {own.state === "changed" && (
        <div>
          <Button onClick={onLook} disabled={busy}>
            Review
          </Button>
        </div>
      )}
      {own.state === "ok" && <Looks own={own} pictures={pictures} />}
      {own.inside && <Inside inside={own.inside} />}
      {lacks.map(({ id, title, version, state }) => (
        <Note key={id}>
          <p>{`It needs ${title} ${version} or newer, ${LACKS[state as keyof typeof LACKS]}. Until then, the parts that use it stay empty.`}</p>
          {title !== id && <small>{id}</small>}
        </Note>
      ))}
      {own.needs.length > lacks.length && (
        <details className={styles.does}>
          <summary>Requirements</summary>
          <ul className={styles.needs}>
            {own.needs.map(({ id, title, version, state }) => (
              <li key={id}>{`${title} ${version} or newer${state === "ok" ? ", which is here" : ""}`}</li>
            ))}
          </ul>
        </details>
      )}
      <Rights own={own} />
      {own.may.length > 0 && (
        <details className={styles.does}>
          <summary>Permissions</summary>
          <MayList may={own.may} />
        </details>
      )}
      <details
        className={styles.does}
        open={asked || isOpen}
        onToggle={(event) => asked || setOpen(event.currentTarget.open)}
      >
        <summary>Used in</summary>
        {(asked || isOpen) && <UsedBy told={uses} />}
      </details>
    </>
  );
  return { state, actions, question, more };
}

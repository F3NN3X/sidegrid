import { useRef, useState } from "react";
import type { WirePackage } from "../../formats/types.ts";
import { Ask } from "../../ui/ask.tsx";
import { Button } from "../../ui/button.tsx";
import type { State } from "../../ui/dot.tsx";
import { Row } from "../../ui/rows.tsx";
import { Tick } from "../../ui/switch.tsx";
import styles from "./package.module.css";
import { MayList } from "./package-question.tsx";

const DOTS: Record<WirePackage["state"], State> = { ok: "ok", missing: "bad", changed: "warn", unknown: "none" };

interface Props {
  own: WirePackage;
  /** Something goes on with one of them. */
  busy: boolean;
  /** Shows what is in it now, after its files were changed. */
  onLook: () => void;
  /** `data`: what it kept goes too. */
  onRemove: (data: boolean) => Promise<unknown>;
}

/** One that is installed: what it does, and removing it. */
export function Package({ own, busy, onLook, onRemove }: Props) {
  const [asked, setAsked] = useState(false);
  const [data, setData] = useState(false);
  const button = useRef<HTMLButtonElement>(null);
  const remove = async () => {
    await onRemove(data);
    setAsked(false);
  };
  const ask = () => {
    setData(false);
    setAsked(true);
  };
  return (
    <Row
      state={DOTS[own.state]}
      title={own.title}
      tip={own.id}
      about={[own.version, own.author && `by ${own.author}`].filter(Boolean).join(" ")}
      actions={
        !asked && (
          <Button ref={button} aria-label={`Remove ${own.title}`} onClick={ask}>
            Remove
          </Button>
        )
      }
    >
      {(own.say || own.may.length > 0 || asked) && (
        <>
          {own.say && <p>{own.say}</p>}
          {own.state === "changed" && (
            <div>
              <Button onClick={onLook} disabled={busy}>
                Look at it
              </Button>
            </div>
          )}
          {own.may.length > 0 && (
            <details className={styles.does}>
              <summary>What it does</summary>
              <MayList may={own.may} />
            </details>
          )}
          {asked && (
            <Ask by={button} yes="Remove" busy={busy} onYes={remove} onNo={() => setAsked(false)}>
              <p>Remove {own.title}? Screens and widgets that use it stay empty.</p>
              {own.kept && (
                <Tick checked={data} onChange={(event) => setData(event.target.checked)}>
                  Also remove what it kept, and its connections with their keys
                </Tick>
              )}
            </Ask>
          )}
        </>
      )}
    </Row>
  );
}

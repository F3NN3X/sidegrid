// The first start after everything was copied from the preview. Nothing has to be done here: it all works as it is.
import { useEffect, useRef } from "react";
import { Button, Buttons } from "../../ui/button.tsx";
import { Note } from "../../ui/note.tsx";
import { go } from "../frame/address.ts";
import { useDisplays } from "../frame/displays.ts";
import type { FirstStart } from "../frame/first-start.ts";
import { move, useNetwork } from "../frame/network.ts";
import { Top } from "../frame/top.tsx";
import { Before } from "./before.tsx";
import styles from "./first-run.module.css";

const names = (all: readonly { title: string }[]) => all.map(({ title }) => `“${title}”`).join(", ");

/** The displays know the preview's address, so it stays until the user is ready for it. */
function Port() {
  const { now, isMoving, why } = useNetwork();
  const displays = useDisplays();
  if (!now) return null;
  const { port, usual, others, pc } = now;
  const off = Array.isArray(displays) ? displays.filter(({ connections }) => connections === 0) : [];
  if (port === usual)
    return (
      <section className={styles.about}>
        <h3>The address</h3>
        <p role="status" className={styles.dim}>
          Sidegrid is at port {port}, its usual one. An address that you typed into another program or a bookmark needs
          that number: <code>http://localhost:{port}</code>
          {others && pc && (
            <>
              , and on other devices <code>{`http://${pc.toLowerCase()}:${port}`}</code>
            </>
          )}
        </p>
        {off.length > 0 && (
          <Note>Off now: {names(off)}. If one stays off, open that address on it and let it in by its code.</Note>
        )}
      </section>
    );
  return (
    <section className={styles.about}>
      <h3>The address</h3>
      <p className={styles.dim}>
        It is still the preview's, port {port}, so every display goes on. Sidegrid's usual port is {usual}. You can move
        now, or later in Settings under Network.
      </p>
      <p className={styles.dim}>
        The displays that are on go there by themselves. One that is off has to be let in again by its code, so turn
        them all on first. An address that you typed, such as in InfoPanel or Rust Panel, or a bookmark, then needs{" "}
        {usual} in place of {port}.
      </p>
      <p className={styles.dim}>
        So does a remote, such as a Stream Deck or a script. One that doesn't come along at once has to be let in again
        by its code: its key is no good any more, as another program can have port {port} then.
      </p>
      {off.length > 0 && <Note kind="status">Off now: {names(off)}.</Note>}
      {why && <Note kind="alert">{why}</Note>}
      <Buttons>
        <Button disabled={isMoving} onClick={() => void move({ port: usual, others: now.others })}>
          Move to port {usual}
        </Button>
      </Buttons>
    </section>
  );
}

/** In place of the steps: there are screens already. */
export function Came({ came, earlier }: { came: NonNullable<FirstStart["came"]> } & Pick<FirstStart, "earlier">) {
  const head = useRef<HTMLHeadingElement>(null);
  // The keys and a screen reader begin with what this is about.
  useEffect(() => head.current?.focus(), []);
  return (
    <>
      <Top title="First start" />
      <div className={styles.run}>
        <main className={styles.page} tabIndex={-1}>
          <div className={styles.inner}>
            <header>
              <h2 ref={head} tabIndex={-1}>
                What you made in the preview is here
              </h2>
              <p className={styles.dim}>
                Your screens, widgets, settings, displays and backups were copied from Sidegrid Preview. You can go on
                at once: nothing below has to be done now.
              </p>
            </header>
            <Port />
            <section className={styles.about}>
              <h3>Coding agents</h3>
              <p className={styles.dim}>
                They are off here until you switch them on. If they were on in the preview, its lines in the settings of
                Claude Code and Codex are then replaced by Sidegrid's.
              </p>
              <Buttons>
                <Button onClick={() => go("sources", "agents")}>Go to Coding agents</Button>
              </Buttons>
            </section>
            <section className={styles.about}>
              <h3>Sidegrid Preview</h3>
              <p className={styles.dim}>
                {came.program
                  ? "It is still installed, and doesn't start with Windows any more. When all is well here, uninstall it in Windows under Settings › Apps. Leave its box for the application data empty, and what you made stays there as a copy: "
                  : "It is uninstalled. What you made there is still in its folder, as a copy: "}
                <code>{came.from}</code>
              </p>
            </section>
            {earlier && <Before earlier={earlier} />}
          </div>
        </main>
        <footer className={styles.foot}>
          <div>
            <span />
            <Button kind="main" onClick={() => go("screens")}>
              Go to Screens
            </Button>
          </div>
        </footer>
      </div>
    </>
  );
}

// What a web page asks about keeping its user signed in. The yes is for a site and for this PC, so it is in the settings and not on the card.
import { useEffect, useState } from "react";
import type { Card } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { Group } from "../../../ui/details.tsx";
import { Dialog } from "../../../ui/dialog.tsx";
import { Note } from "../../../ui/note.tsx";
import { Switch } from "../../../ui/switch.tsx";
import { isEditor } from "../../editor.ts";
import { put } from "../../files/fields.ts";
import { allowed, isAllowed, isListed, siteOf } from "../../files/sites.ts";
import { useFile } from "../../files/use.ts";
import { Line } from "../../form/line.tsx";
import { inApp, openSettings, wholeSite } from "../../frame/app.ts";
import { SignIn } from "../../frame/sign-in.tsx";
import { orNone } from "./changes.ts";
import type { SetCard } from "./panel.tsx";

const HINT = "Only in a display window of the Sidegrid app on this PC. Reload interval isn't used then.";

export function Keep({ card, setCard }: { card: Card; setCard: SetCard }) {
  const { file, doc } = useFile("settings");
  const [isAsking, ask] = useState(false);
  const chosen = card.settings as { url?: unknown; keep?: unknown } | undefined;
  const site = siteOf(chosen?.url);
  const whole = useWhole(isAsking ? site : undefined);
  const isOn = chosen?.keep === true;
  // Another PC can't say yes for this one, and doesn't see the address either.
  if (isEditor) return null;
  const turn = (to: boolean) =>
    setCard((now) =>
      put(now, "settings", orNone(put({ ...now.settings } as { keep?: boolean }, "keep", to || undefined))),
    );
  const may = site !== undefined && isAllowed(doc, site);
  const why = !site ? "Enter an address first." : !inApp ? "Turn this on in the Sidegrid app on this PC." : undefined;
  return (
    <Group title="Sign-in">
      <Line label="Keep me signed in" hint={why ?? HINT} onReset={isOn ? () => turn(false) : undefined}>
        <Switch
          checked={isOn}
          disabled={!doc || (!isOn && why !== undefined)}
          onChange={({ target }) => (target.checked && !may ? ask(true) : turn(target.checked))}
        />
      </Line>
      {isOn && site && doc && !isListed(doc, site) && (
        <Note>
          <p>This address doesn't use https. Add it under Local web addresses first.</p>
          <Button onClick={() => openSettings("network")}>Open settings</Button>
        </Note>
      )}
      {isOn && site && doc && !may && (
        <Note>
          <p>{`${site} isn't allowed to keep you signed in on this PC.`}</p>
          {inApp && <Button onClick={() => ask(true)}>Allow…</Button>}
        </Note>
      )}
      {isOn && site && may && inApp && isListed(doc, site) && <SignIn address={String(chosen?.url).trim()} />}
      {isAsking && site && (
        <Dialog
          title="Keep you signed in?"
          help="own-widgets/signing-in"
          onClose={() => ask(false)}
          foot={
            <>
              <Button onClick={() => ask(false)}>Cancel</Button>
              <Button
                kind="main"
                // Not before it is said what that allows.
                disabled={whole === undefined}
                onClick={() => {
                  file.change(allowed(site));
                  turn(true);
                  ask(false);
                }}
              >
                Allow
              </Button>
            </>
          }
        >
          <p>
            <strong>{site}</strong>
          </p>
          {whole !== undefined && (
            <p>{whole ? `This allows all of ${whole}, not only this address.` : "This allows only this address."}</p>
          )}
          <p>
            Anyone who can touch a display with this page uses this site as you. They can read, send, change and buy
            what you can there. Don't allow a site where that would be a problem, such as your bank.
          </p>
          <p>Links to sites you haven't allowed aren't opened there. Sign-ins stay on this PC.</p>
        </Dialog>
      )}
    </Group>
  );
}

/** All that is allowed with this site, once the app has said it. */
function useWhole(site: string | undefined) {
  const [said, setSaid] = useState<{ of: string; whole: string }>();
  useEffect(() => {
    if (!site) return;
    let isOver = false;
    wholeSite(site).then((whole) => isOver || setSaid({ of: site, whole }));
    return () => {
      isOver = true;
    };
  }, [site]);
  return said?.of === site ? said?.whole : undefined;
}

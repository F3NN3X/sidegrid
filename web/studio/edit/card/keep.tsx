// What a web page asks about being shown in Sidegrid's own browser, which also keeps its user signed in. The yes is for a site and for this PC, so it is in the settings and not on the card.
import { useEffect, useState } from "react";
import { videoAt } from "../../../engine/elements/web/youtube.ts";
import type { Card } from "../../../formats/types.ts";
import { Button } from "../../../ui/button.tsx";
import { Choice } from "../../../ui/choice.tsx";
import { Group } from "../../../ui/details.tsx";
import { Dialog } from "../../../ui/dialog.tsx";
import { Note } from "../../../ui/note.tsx";
import { Switch } from "../../../ui/switch.tsx";
import { isEditor } from "../../editor.ts";
import { put } from "../../files/fields.ts";
import { useRefuses } from "../../files/refuses.ts";
import { allowed, isAllowed, isListed, siteOf } from "../../files/sites.ts";
import { useFile } from "../../files/use.ts";
import { Line } from "../../form/line.tsx";
import { inApp, openSettings, wholeSite } from "../../frame/app.ts";
import { SignIn } from "../../frame/sign-in.tsx";
import { orNone } from "./changes.ts";
import type { SetCard } from "./panel.tsx";
import { clientOf, type Seen, Sees } from "./sees.tsx";

const HINT =
  "For sites that refuse to be shown in a card, and to stay signed in. Only in a display window of the app on this PC. Reload interval isn't used then.";
/** A page in a card's frame can't be told that it is on another device. */
const CLOSED = "With this on you can also choose which device the site sees.";

const UNSEEN = [
  { value: "stops", title: "Stop after 5 minutes" },
  { value: "runs", title: "Keep running" },
] as const;

export function Keep({ card, setCard }: { card: Card; setCard: SetCard }) {
  const { file, doc } = useFile("settings");
  const [isAsking, ask] = useState(false);
  const chosen = card.settings as
    | { url?: unknown; keep?: unknown; runs?: unknown; sees?: unknown; agent?: unknown }
    | undefined;
  const site = siteOf(chosen?.url);
  const whole = useWhole(isAsking ? site : undefined);
  const isOn = chosen?.keep === true;
  const address = String(chosen?.url ?? "").trim();
  // A video of YouTube's is shown by a page that lets itself be.
  const refuses = useRefuses(isOn || isEditor || videoAt(address) ? undefined : address);
  // Another PC can't say yes for this one, and doesn't see the address either.
  if (isEditor) return null;
  const set = (what: "keep" | "runs" | "sees" | "agent", to?: true | string) =>
    setCard(
      (now) => put(now, "settings", orNone(put({ ...now.settings } as Record<string, unknown>, what, to))),
      what === "agent" ? { as: what } : undefined,
    );
  const turn = (to: boolean) => set("keep", to || undefined);
  const may = site !== undefined && isAllowed(doc, site);
  const start = () => (may ? turn(true) : ask(true));
  const text = (of: unknown) => (typeof of === "string" ? of : undefined);
  const seen: Seen = { sees: text(chosen?.sees), agent: text(chosen?.agent) };
  const runs = chosen?.runs === true;
  const why = !site ? "Enter an address first." : !inApp ? "Turn this on in the Sidegrid app on this PC." : undefined;
  return (
    <Group title="Browser">
      {refuses && (
        <Note>
          <p>This site refuses to be shown in a card. Sidegrid's own browser can show it.</p>
          {!why && <Button onClick={start}>Turn on…</Button>}
        </Note>
      )}
      <Line
        label="Show in Sidegrid's own browser"
        hint={why ?? (isOn ? HINT : `${HINT} ${CLOSED}`)}
        onReset={isOn ? () => turn(false) : undefined}
      >
        <Switch
          checked={isOn}
          disabled={!doc || (!isOn && why !== undefined)}
          onChange={({ target }) => (target.checked ? start() : turn(false))}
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
          <p>{`${site} isn't allowed in Sidegrid's own browser on this PC.`}</p>
          {inApp && <Button onClick={() => ask(true)}>Allow…</Button>}
        </Note>
      )}
      {isOn && site && may && inApp && isListed(doc, site) && <SignIn address={address} client={clientOf(seen)} />}
      {isOn && <Sees {...seen} set={set} />}
      {isOn && (
        <Line
          label="When not shown"
          hint={runs ? "Uses as much memory as an open browser tab, also while another page is shown." : undefined}
          onReset={runs ? () => set("runs") : undefined}
        >
          <Choice
            options={UNSEEN}
            value={runs ? "runs" : "stops"}
            onChange={({ target }) => set("runs", target.value === "runs" || undefined)}
          />
        </Line>
      )}
      {isAsking && site && (
        <Dialog
          title="Show in Sidegrid's own browser?"
          help="own-widgets/sidegrids-own-browser"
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

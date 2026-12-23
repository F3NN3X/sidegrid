import { useEffect, useMemo, useRef, useState } from "react";
import type { Web } from "../../../formats/types";
import { useRead } from "../../read";
import type { Scope } from "../../scope";
import { useSeen } from "../../seen";
import { common } from "../common";
import { Line } from "../text/text";

/** Milliseconds after which a page is said to be silent. It is still waited for. */
const PATIENCE = 20_000;
const MINUTE = 60_000;
/** The most minutes between two times, as the schema has it. A value can say more. */
const LONGEST = 1440;

/**
 * What a stranger's page may do: run its scripts and send its forms. Everything else is left out, so it has no origin, and with that no way to
 * the page around it or to anything that is kept here; and it can't open a window, move this page, ask in a dialog or save a file.
 */
const SANDBOX = "allow-scripts allow-forms";
/** Without a cookie or anything else that this browser has kept of the site. What the site leaves is gone when our own page is loaded again. */
const FORGETFUL = { credentialless: true };

const SAID = {
  silent: "The page hasn't answered yet.",
  refused: "This page may not be shown until Sidegrid's own page is loaded again.",
};

type Is = "there" | "silent" | "refused";

function Frame({ src, told }: { src: string; told: (is: Is) => void }) {
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  useEffect(() => {
    timer.current = setTimeout(told, PATIENCE, "silent");
    // The browser says which address its rules for our page kept out. What a site itself refuses it says in the frame, and to nobody else.
    const refused = ({ effectiveDirective, blockedURI }: SecurityPolicyViolationEvent) => {
      if (effectiveDirective === "frame-src" && blockedURI.startsWith(new URL(src).origin)) told("refused");
    };
    document.addEventListener("securitypolicyviolation", refused);
    return () => {
      clearTimeout(timer.current);
      document.removeEventListener("securitypolicyviolation", refused);
    };
  }, [src, told]);
  return (
    <iframe
      title="Web page"
      sandbox={SANDBOX}
      allow=""
      referrerPolicy="no-referrer"
      {...FORGETFUL}
      src={src}
      onLoad={() => {
        clearTimeout(timer.current);
        told("there");
      }}
    />
  );
}

/** A web page in a closed frame. It is there only while somebody can see it. */
export function WebElement({ spec, scope }: { spec: Web; scope: Scope }) {
  const node = useRef<HTMLDivElement>(null);
  const isSeen = useSeen(node);
  const readAddress = useMemo(() => {
    const read = scope.text(spec.web);
    return (look: Parameters<typeof read>[0]) => read(look).text.trim();
  }, [scope, spec.web]);
  const readMinutes = useMemo(() => {
    const { minutes = 0 } = spec;
    if (typeof minutes === "number") return () => minutes;
    const read = scope.raw(minutes);
    return (look: Parameters<typeof read>[0]) => Number(read(look).value) || 0;
  }, [scope, spec]);
  const [address, minutes] = [useRead(scope, readAddress), useRead(scope, readMinutes)];
  const frame = useMemo(() => scope.source.frame(address), [scope.source, address]);
  const [round, setRound] = useState(0);
  const [now, setNow] = useState<{ of: string; is: Is }>();
  const { clock } = scope.source;
  useEffect(() => {
    if (!isSeen || minutes <= 0) return;
    return clock.every(Math.min(Math.max(minutes, 1), LONGEST) * MINUTE, () => setRound((last) => last + 1));
  }, [isSeen, minutes, clock]);
  // Loaded again it is another frame, and until that has come nothing is known of it.
  const of = `${round} ${address}`;
  const told = useMemo(
    () => (is: Is) => {
      // What the browser refused is loaded too, as an empty page.
      setNow((last) => (last?.of === of && last.is === "refused" ? last : { of, is }));
    },
    [of],
  );
  const src = frame && "src" in frame ? frame.src : undefined;
  const why = frame && "why" in frame ? frame.why : undefined;
  const is = !frame ? "empty" : why !== undefined ? "refused" : now?.of === of ? now.is : "waiting";
  const say = why ?? (is === "silent" || is === "refused" ? SAID[is] : undefined);
  return (
    <div className="web" {...common(spec)} data-is={is} ref={node}>
      {!frame && (
        <div className="said">
          <Line part="text" size="XS" template={spec.web} align="center" lines={3} scope={scope} />
        </div>
      )}
      {say && (
        <div className="said">
          <Line key={say} part="label" template={say} align="center" lines={4} scope={scope} />
        </div>
      )}
      {src && isSeen && <Frame key={of} src={src} told={told} />}
    </div>
  );
}

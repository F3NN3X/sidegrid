import { useEffect, useMemo, useReducer, useRef, useState } from "react";
import type { Web } from "../../../formats/types";
import { touches } from "../../actions/use";
import { Icon } from "../../icons/icon";
import { useRead } from "../../read";
import type { Read, Scope } from "../../scope";
import { useSeen } from "../../seen";
import { common } from "../common";
import { Line } from "../text/text";
import { videoAt } from "./youtube";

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
/**
 * What a video of YouTube's may do besides: be of its own origin, without which its player doesn't run, and fill the display. Only a frame
 * whose address videoAt made has this. It is never our origin, so the way to the page around it stays as shut, and what a sandbox keeps from
 * every page (windows, moving this page, dialogs, files) it keeps from this one. The player doesn't start without knowing which site shows
 * it, so it hears our origin, and no more of the address than that.
 */
const VIDEO = {
  sandbox: `${SANDBOX} allow-same-origin`,
  allow: "fullscreen",
  referrerPolicy: "strict-origin",
} as const;
const PAGE = { sandbox: SANDBOX, allow: "", referrerPolicy: "no-referrer" } as const;

const SAID = {
  silent: "Waiting for page…",
  refused: "Reload this display to apply web page permissions.",
  left: "Video closed after redirecting to another page.",
};

type Is = "there" | keyof typeof SAID;

function Frame({ src, video, told }: { src: string; video: string | undefined; told: (is: Is) => void }) {
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const loads = useRef(0);
  useEffect(() => {
    timer.current = setTimeout(told, PATIENCE, "silent");
    // The browser says which address its rules for our page kept out. What a site itself refuses it says in the frame, and to nobody else.
    const refused = ({ effectiveDirective, blockedURI }: SecurityPolicyViolationEvent) => {
      if (effectiveDirective === "frame-src" && blockedURI.startsWith(new URL(video ?? src).origin)) told("refused");
    };
    document.addEventListener("securitypolicyviolation", refused);
    return () => {
      clearTimeout(timer.current);
      document.removeEventListener("securitypolicyviolation", refused);
    };
  }, [src, video, told]);
  return (
    <iframe
      title="Web page"
      {...(video ? VIDEO : PAGE)}
      {...FORGETFUL}
      src={video ?? src}
      onLoad={() => {
        clearTimeout(timer.current);
        loads.current++;
        // What a video may do is for the page we chose. One that it goes on to is closed once it is there, so it has that for a moment; where
        // YouTube itself sends the first request elsewhere, nobody here can tell.
        told(video && loads.current > 1 ? "left" : "there");
      }}
    />
  );
}

/** Has the card fill the display. It lies over the page, which keeps every touch on it to itself. */
function Grow({ minutes, scope }: { minutes: number; scope: Scope }) {
  const ref = useMemo(() => {
    const { fingers, wide, card } = scope;
    return touches(fingers, { tap: () => ({ run: async () => wide.turn(card.id, minutes) }) });
  }, [scope, minutes]);
  return (
    <button type="button" className="sizes grow" aria-label="Full screen" ref={ref}>
      <Icon name="full-screen" scope={scope} />
    </button>
  );
}

/** A number of minutes, or the setting that says it. */
const minutesOf = (minutes: Web["minutes"] = 0, scope: Scope): Read<number> => {
  if (typeof minutes === "number") return () => minutes;
  const read = scope.raw(minutes);
  return (look) => Math.max(Number(read(look).value) || 0, 0);
};

/** A web page in a closed frame. It is there only while somebody can see it. */
export function WebElement({ spec, scope }: { spec: Web; scope: Scope }) {
  const node = useRef<HTMLDivElement>(null);
  const isSeen = useSeen(node);
  const readAddress = useMemo(() => {
    const read = scope.text(spec.web);
    return (look: Parameters<typeof read>[0]) => read(look).text.trim();
  }, [scope, spec.web]);
  const [readMinutes, readStays, readFull] = useMemo(() => {
    const { minutes, fullMinutes, full = false } = spec;
    const read = typeof full === "string" ? scope.raw(full) : undefined;
    const isFull: Read<boolean> = (look) => (read ? read(look).value === true : full === true);
    return [minutesOf(minutes, scope), minutesOf(fullMinutes, scope), isFull];
  }, [scope, spec]);
  const [address, minutes] = [useRead(scope, readAddress), useRead(scope, readMinutes)];
  const [stays, isFull] = [useRead(scope, readStays), useRead(scope, readFull)];
  const [times, askAgain] = useReducer((last: number) => last + 1, 0);
  useEffect(() => {
    const stop = scope.source.onFrames?.(askAgain);
    // It can have changed since it was drawn.
    if (stop) askAgain();
    return stop;
  }, [scope.source]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: again each time the source tells.
  const frame = useMemo(() => scope.source.frame(address), [scope.source, address, times]);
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
      setNow((last) => (last?.of === of && (last.is === "refused" || last.is === "left") ? last : { of, is }));
    },
    [of],
  );
  const src = frame && "src" in frame ? frame.src : undefined;
  const why = frame && "why" in frame ? frame.why : undefined;
  const is = !frame ? "empty" : why !== undefined ? "refused" : now?.of === of ? now.is : "waiting";
  const say = why ?? (is === "silent" || is === "refused" || is === "left" ? SAID[is] : undefined);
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
      {src && isSeen && is !== "left" && <Frame key={of} src={src} video={videoAt(address)} told={told} />}
      {isFull && why === undefined && <Grow minutes={Math.min(stays, LONGEST)} scope={scope} />}
    </div>
  );
}

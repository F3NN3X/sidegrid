import { type CSSProperties, useCallback, useEffect, useMemo, useReducer, useRef, useState } from "react";
import type { Web } from "../../../formats/types";
import { touches } from "../../actions/use";
import { Icon } from "../../icons/icon";
import { useRead } from "../../read";
import type { Read, Scope } from "../../scope";
import { useSeen } from "../../seen";
import { common } from "../common";
import { Line } from "../text/text";
import { ELSEWHERE, SITE_SAYS, Site, useKept } from "./site";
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

interface Framed {
  src: string;
  video: string | undefined;
  /** How large a page is drawn: 1 is as it comes. */
  zoom: number;
  told: (is: Is) => void;
}

function Frame({ src, video, zoom, told }: Framed) {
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
      style={video || zoom === 1 ? undefined : ({ "--zoom": zoom } as CSSProperties)}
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

/** Loads the page again. `place`: again is in the middle of a card whose page is gone, and reload in the corner of one that is there. */
function Again({ again, place, scope }: { again: () => void; place: "again" | "reload"; scope: Scope }) {
  const ref = useMemo(() => {
    const run = async () => {
      again();
      return { isDone: true as const };
    };
    return touches(scope.fingers, { tap: () => ({ run }) });
  }, [scope, again]);
  return (
    <button type="button" className={`sizes ${place}`} aria-label="Load again" ref={ref}>
      <Icon name="refresh" scope={scope} />
    </button>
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

/** True, or the setting that says it. */
const isOn = (is: boolean | string = false, scope: Scope): Read<boolean> => {
  if (typeof is !== "string") return () => is;
  const read = scope.raw(is);
  return (look) => read(look).value === true;
};

/** A number of minutes, or the setting that says it. */
const minutesOf = (minutes: Web["minutes"] = 0, scope: Scope): Read<number> => {
  if (typeof minutes === "number") return () => minutes;
  const read = scope.raw(minutes);
  return (look) => Math.max(Number(read(look).value) || 0, 0);
};

/** How large a page is drawn, or the setting that says it. As the schema has it: a value can say more. */
const zoomOf = (zoom: Web["zoom"] = 100, scope: Scope): Read<number> => {
  const within = (percent: unknown) => Math.min(Math.max(Number(percent) || 100, 50), 150) / 100;
  if (typeof zoom === "number") return () => within(zoom);
  const read = scope.raw(zoom);
  return (look) => within(read(look).value);
};

/** A web page in a closed frame, or a site that keeps the user signed in. It is there only while somebody can see it. */
export function WebElement({ spec, scope }: { spec: Web; scope: Scope }) {
  const node = useRef<HTMLDivElement>(null);
  const isSeen = useSeen(node);
  const readAddress = useMemo(() => {
    const read = scope.text(spec.web);
    return (look: Parameters<typeof read>[0]) => read(look).text.trim();
  }, [scope, spec.web]);
  const [readMinutes, readStays, readFull, readReload, readKeep] = useMemo(() => {
    const { minutes, fullMinutes, full, reload, keep } = spec;
    const [of, on] = [(one: Web["minutes"]) => minutesOf(one, scope), (one?: boolean | string) => isOn(one, scope)];
    return [of(minutes), of(fullMinutes), on(full), on(reload), on(keep)];
  }, [scope, spec]);
  const [address, minutes] = [useRead(scope, readAddress), useRead(scope, readMinutes)];
  const [stays, isFull] = [useRead(scope, readStays), useRead(scope, readFull)];
  const [keeps, hasReload] = [useRead(scope, readKeep), useRead(scope, readReload)];
  const zoom = useRead(
    scope,
    useMemo(() => zoomOf(spec.zoom, scope), [spec.zoom, scope]),
  );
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
  const { sites } = scope.source;
  const asks = keeps && frame !== undefined;
  const [kept, setKept] = useKept(asks && isSeen);
  // One that may not, or can't, is shown as every other web page.
  const isSite = asks && (!sites || (kept.is !== "no" && kept.is !== "failed"));
  const low = asks && sites ? (kept.refused ?? SITE_SAYS[kept.is]) : undefined;
  const src = frame && "src" in frame ? frame.src : undefined;
  const why = frame && "why" in frame ? frame.why : undefined;
  const is = !frame
    ? "empty"
    : isSite
      ? kept.is === "there"
        ? "there"
        : "waiting"
      : why !== undefined
        ? "refused"
        : now?.of === of
          ? now.is
          : "waiting";
  const hasButtons = isSite ? sites !== undefined : why === undefined;
  const hasEnded = isSite && kept.is === "ended";
  // A frame of a stranger's page doesn't say where in it somebody is, so it begins at its address again.
  const ofSite = isSite ? kept.again : undefined;
  const again = useCallback(() => (ofSite ? ofSite() : setRound((last) => last + 1)), [ofSite]);
  const say = isSite
    ? sites
      ? undefined
      : ELSEWHERE
    : (why ?? (is === "silent" || is === "refused" || is === "left" ? SAID[is] : undefined));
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
      {asks && sites && isSeen && <Site key={address} sites={sites} told={setKept} />}
      {low && (
        <div className="said low">
          <Line key={low} part="label" template={low} align="center" lines={2} scope={scope} />
        </div>
      )}
      {src && !isSite && isSeen && is !== "left" && (
        <div className="framed">
          <Frame key={of} src={src} video={videoAt(address)} zoom={zoom} told={told} />
        </div>
      )}
      {hasEnded && <Again again={again} place="again" scope={scope} />}
      {hasReload && hasButtons && !hasEnded && frame && <Again again={again} place="reload" scope={scope} />}
      {isFull && hasButtons && <Grow minutes={Math.min(stays, LONGEST)} scope={scope} />}
    </div>
  );
}

// Plays what a value names: a clip in a <video>, and a stream of pictures, as cameras send it, in an <img>. Which of them it is shows only when
// it comes, so the first is tried and then the other.
import type { Source } from "../../source";

/** Milliseconds until it is asked for again when there was nothing. */
const AGAIN = 15_000;
/** Until the first of it has to be there. */
const PATIENCE = 20_000;
/** An <img> doesn't say when its stream has ended, so it gets a new one each time so many milliseconds have gone. */
const RENEWED = 300_000;

type Kind = "clip" | "pictures";
interface Shown {
  /** Something of it can be seen. */
  there: () => void;
  /** Whether a clip has its sound now. */
  hasSound: () => boolean;
  stop: AbortSignal;
}

const pause = (ms: number, stop: AbortSignal) =>
  new Promise<void>((done) => {
    const end = () => {
      clearTimeout(timer);
      stop.removeEventListener("abort", end);
      done();
    };
    const timer = setTimeout(end, ms);
    stop.addEventListener("abort", end);
  });

/** Comes back when it is over, or never was anything: whether it was. The node goes with `stop`, or when it was nothing. */
function show(kind: Kind, address: string, on: Element, { there, hasSound, stop }: Shown): Promise<boolean> {
  const node = document.createElement(kind === "clip" ? "video" : "img");
  node.className = "plays";
  let isThere = false;
  return new Promise((done) => {
    const end = () => {
      clearTimeout(timer);
      stop.removeEventListener("abort", end);
      // It lets go of its connection only when it has nothing to load.
      node.removeAttribute("src");
      if (node instanceof HTMLVideoElement) node.load();
      node.remove();
      done(isThere);
    };
    const timer = setTimeout(() => (isThere ? undefined : end()), PATIENCE);
    const begun = () => {
      if (isThere) return;
      isThere = true;
      node.setAttribute("data-there", "");
      // The one before goes now, so nothing flickers.
      there();
    };
    stop.addEventListener("abort", end);
    node.addEventListener("error", end);
    node.addEventListener(kind === "clip" ? "loadeddata" : "load", begun);
    if (node instanceof HTMLVideoElement) {
      // Muted as an attribute too: only then does it begin by itself.
      Object.assign(node, { muted: true, defaultMuted: true, autoplay: true, loop: true, playsInline: true });
      node.addEventListener("loadeddata", () => {
        node.muted = !hasSound();
      });
      node.addEventListener("ended", end);
    } else {
      node.alt = "";
      node.draggable = false;
    }
    on.append(node);
    node.src = address;
  });
}

/** Plays it in `on` until `stop`. `told` hears whether there is something to see. */
export async function play(
  name: string,
  source: Source,
  on: Element,
  told: (isThere: boolean) => void,
  hasSound: () => boolean,
  stop: AbortSignal,
) {
  let last: Kind | undefined;
  /** Those that play now: for a moment there are two, when a stream gets a new one. */
  let before = new AbortController();
  stop.addEventListener("abort", () => before.abort());
  /** Whether it was something. Comes back when that is over, or when it is time for a new one. */
  const attempt = async (kind: Kind): Promise<boolean> => {
    const mine = new AbortController();
    const end = () => {
      stop.removeEventListener("abort", end);
      mine.abort();
    };
    stop.addEventListener("abort", end);
    const found = await source.stream(name, mine.signal).catch(() => undefined);
    if (!found || stop.aborted) {
      end();
      return false;
    }
    const there = () => {
      before.abort();
      before = mine;
      told(true);
    };
    const over = show(found.kind ?? kind, found.address, on, { there, hasSound, stop: mine.signal }).finally(end);
    if (kind !== "pictures") return over;
    const rest = new AbortController();
    const first = await Promise.race([over, pause(RENEWED, rest.signal).then(() => true)]);
    rest.abort();
    return first;
  };
  while (!stop.aborted) {
    const kinds: Kind[] = last === "pictures" ? ["pictures", "clip"] : ["clip", "pictures"];
    let wasThere = false;
    for (const kind of kinds) {
      if (stop.aborted) return;
      wasThere = await attempt(kind);
      if (wasThere) {
        last = kind;
        break;
      }
    }
    if (stop.aborted || wasThere) continue;
    before.abort();
    // It played until now, and there may only have been no place for a second one beside it.
    if (last) {
      last = undefined;
      continue;
    }
    told(false);
    await pause(AGAIN, stop);
  }
}

// Keeps the device's screen on for as long as the page is seen. A browser does that when it is asked, but only at https or on this PC. At
// http a video does it. Not any: Chrome counts a silent one only when it fills much of the page, Firefox not at all, but both count a live
// picture, whatever is on it. So a black one is played behind the display. It has no sound, so nothing else on the device hears of it.

/** Begins to keep it on, and gives what ends that. */
type Keeps = () => Promise<() => void>;

const byAsking: Keeps = async () => {
  const lock = await navigator.wakeLock.request("screen");
  return () => void lock.release();
};

const byPicture: Keeps = async () => {
  const [canvas, video] = [document.createElement("canvas"), document.createElement("video")];
  canvas.width = canvas.height = 16;
  const brush = canvas.getContext("2d", { alpha: false });
  const stream = canvas.captureStream();
  // Only what is drawn from now on is in the picture.
  brush?.fillRect(0, 0, canvas.width, canvas.height);
  const end = () => {
    for (const track of stream.getTracks()) track.stop();
    video.srcObject = null;
    video.remove();
  };
  Object.assign(video, { className: "awake", muted: true, playsInline: true, disableRemotePlayback: true });
  video.setAttribute("aria-hidden", "true");
  video.srcObject = stream;
  document.body.append(video);
  try {
    await video.play();
  } catch (error) {
    end();
    throw error;
  }
  return end;
};

/** Safari, and every browser on an iPhone or iPad: no silent video keeps the screen on there. */
const isApple = () => navigator.vendor.startsWith("Apple");

/** How this browser can do it. Undefined: not at all. */
export function wayOf(): Keeps | undefined {
  if ("wakeLock" in navigator) return byAsking;
  return isApple() || !("captureStream" in HTMLCanvasElement.prototype) ? undefined : byPicture;
}

/** Does it whenever the page is seen: a browser lets go of it when it isn't. `refused` is told when it can't be. */
export function keepAwake(keeps: Keeps, refused: () => void): () => void {
  const stop = new AbortController();
  let end: Promise<(() => void) | undefined> | undefined;
  const letGo = () => {
    void end?.then((end) => end?.());
    end = undefined;
  };
  const look = () => {
    letGo();
    if (document.hidden || stop.signal.aborted) return;
    end = keeps().catch((error) => {
      // Such as with a battery that is nearly empty. It is tried again when the page is seen again.
      console.warn("The device doesn't stay awake:", error);
      if (!stop.signal.aborted) refused();
      return undefined;
    });
  };
  document.addEventListener("visibilitychange", look, { signal: stop.signal });
  look();
  return () => {
    stop.abort();
    letGo();
  };
}

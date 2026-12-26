import { expect, it } from "vitest";
import { videoAt } from "./youtube";

const ID = "aB3_-xyZ019";
const VIDEO = `https://www.youtube-nocookie.com/embed/${ID}`;

it("knows the links that are copied from YouTube", () => {
  for (const link of [
    `https://www.youtube.com/watch?v=${ID}`,
    `https://youtube.com/watch?list=x&v=${ID}&t=10s`,
    `https://m.youtube.com/watch?v=${ID}#here`,
    `https://youtu.be/${ID}?si=abc`,
    `https://www.youtube.com/shorts/${ID}`,
    `https://www.youtube.com/live/${ID}?feature=share`,
    `https://www.youtube.com/embed/${ID}?autoplay=1`,
  ])
    expect(videoAt(link), link).toBe(VIDEO);
});

it("takes nothing else for one, so that it keeps the closed frame", () => {
  for (const address of [
    "",
    "youtube",
    "https://www.youtube.com/",
    "https://www.youtube.com/watch",
    "https://www.youtube.com/watch?v=short",
    `https://www.youtube.com/watch?v=${ID}x`,
    `https://www.youtube.com/watch?v=${ID.slice(1)}%0A`,
    `https://www.youtube.com/watch?v=../../${ID}`,
    "https://www.youtube.com/embed/live_stream?channel=x",
    "https://www.youtube.com/embed/videoseries?list=x",
    `https://www.youtube.com/redirect?q=${ID}`,
    `https://youtu.be/${ID.slice(0, 9)}/x`,
    `http://www.youtube.com/watch?v=${ID}`,
    `https://www.youtube.com:8443/watch?v=${ID}`,
    `https://me@www.youtube.com/watch?v=${ID}`,
    `https://www.youtube.com.example.com/watch?v=${ID}`,
    `https://example.com/embed/${ID}`,
    `https://notyoutu.be/${ID}`,
    `javascript:alert("https://youtu.be/${ID}")`,
  ])
    expect(videoAt(address), address).toBeUndefined();
});

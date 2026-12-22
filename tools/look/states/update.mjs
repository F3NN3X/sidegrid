import { button, LONG } from "../made-up.mjs";

const news = [
  "- Displays come back sooner after the PC slept.",
  "- The clock has a face with a date.",
  "- A widget that has no room says so where you move it, and not only on the display.",
].join("\n");
const much = Array.from(
  { length: 30 },
  (_, i) => `- ${i + 1}: ${i % 7 === 0 ? LONG : "Something is better than before."}`,
);
/** What somebody else could write there: it is shown as text. */
const odd = `<img src=x onerror=alert(1)> <b>bold</b>\n\n${"without-a-break-".repeat(12)}`;
const usual = {
  installed: true,
  version: "2.0.0-beta.1",
  beta: true,
  doing: "nothing",
  channel: "beta",
  wanted: false,
  looked: "2026-12-22T18:00:00Z",
};
const found = { version: "2.0.0-beta.2", news, ready: true, later: false };
const says = (more) => ({ update_state: { ...usual, ...more }, terminal: false });
const settings = (name, more, act) => ({
  name,
  window: "settings",
  at: "updates",
  says: says(more),
  until: (p) => p.getByRole("heading", { name: "Updates", exact: true }),
  act,
});
const asks = async (p) => {
  await button(p, "What is new").click();
  await p.getByRole("dialog").waitFor();
};
const studio = (name, more, act) => ({
  name,
  at: "screens",
  isInApp: true,
  says: says(more),
  until: (p) => p.getByRole("status", { name: /update/ }),
  act,
});

export const states = [
  settings("newest", {}),
  settings("never", { looked: null }),
  settings("looking", { doing: "looking" }),
  settings("no-list", { silence: "no-list", channel: "stable", looked: null }),
  settings("nobody", {
    silence: "nobody",
    wrong: { during: "looking", say: "Nobody says which versions there are now. Look again later." },
  }),
  settings("found", { found: { ...found, ready: false } }),
  settings("fetching", { found: { ...found, ready: false }, doing: "fetching", percent: 43 }),
  settings("not-installed", { installed: false, looked: null }),
  settings("question", { found }, asks),
  settings("question-much", { found: { ...found, news: much.join("\n"), ready: false } }, asks),
  settings("question-odd", { found: { ...found, news: odd } }, asks),
  settings(
    "question-fetching",
    { found: { ...found, ready: false }, doing: "fetching", percent: 43, wanted: true },
    asks,
  ),
  settings("question-saving", { found, doing: "saving" }, asks),
  settings(
    "question-failed",
    {
      found,
      wrong: {
        during: "saving",
        say: "There can be no backup before it, so it isn't installed: there is no room left on the disk.",
      },
    },
    asks,
  ),
  settings(
    "question-unsaved",
    {
      found,
      wrong: {
        during: "saving",
        say: "Something in the studio isn't saved. Save it there or take it back, and try it again.",
      },
    },
    asks,
  ),
  settings(
    "question-without",
    {
      found,
      wrong: {
        during: "saving",
        say: "There can be no backup before it, so it isn't installed: your files can't be read.",
        without: true,
      },
    },
    asks,
  ),
  settings("after", { after: { from: "2.0.0-beta.0", to: "2.0.0-beta.1", done: true } }),
  {
    ...settings("terminal", {}),
    at: "start",
    until: (p) => p.getByRole("switch", { name: "The sidegrid command in the terminal" }),
  },
  studio("card", { found }),
  studio("card-question", { found }, asks),
  studio("card-after", { after: { from: "2.0.0-beta.0", to: "2.0.0-beta.1", done: true } }),
  studio("card-failed", { after: { from: "2.0.0-beta.1", to: "2.0.0-beta.2", done: false } }),
];

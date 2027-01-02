// Rules about the code that the linter can't hold: node tools/rules.mjs. Each was broken once, and cost a display or a server dearly.
import { globSync, readFileSync } from "node:fs";

/** `is` stands in none of the files of `of`, apart from those in `but`. */
const RULES = [
  {
    of: "{crates/*,desktop}/src/**/*.rs",
    is: /reqwest::Client(Builder)?\b/,
    // `programs.rs` asks the sensor programs, `releases.rs` the app's own updates.
    but: ["src/net.rs", "net/certificate.rs", "net/service.rs", "sensors/programs.rs", "desktop/src/releases.rs"],
    why: "Requests go through Net (crates/sidegrid-sources/src/net.rs): it checks addresses, asks in turns and waits after a failure.",
  },
  {
    of: "crates/sidegrid-server/src/http/**/*.rs",
    is: /"no-cache"/,
    // `pages.rs` gives what is built into the app, `library.rs` small pictures in the studio.
    but: ["http/answer.rs", "http/pages.rs", "http/library.rs"],
    why: "Give a file with unless_had (http/answer.rs). Without a tag the whole file goes out each time.",
  },
  {
    of: "web/engine/**/*.css",
    is: /transition[^;{}]*stroke-dash/,
    but: ["gauge/gauge.css", "rings/rings.css", "theme/drawn.css"],
    why: "Move with transform, opacity or clip-path. A stroke's dashes are drawn anew for each picture.",
  },
  {
    of: "web/**/*.css",
    is: /app-region/,
    but: ["studio/frame/top.module.css"],
    why: "Only the top line of the studio has an app-region: with one on what comes and goes, the app froze for minutes.",
  },
];

let wrong = 0;
for (const { of, is, but, why } of RULES) {
  const files = globSync(of).map((file) => file.replaceAll("\\", "/"));
  for (const end of but) {
    if (files.some((file) => file.endsWith(end) && is.test(readFileSync(file, "utf8")))) continue;
    console.error(`tools/rules.mjs lets ${end} do what it doesn't do any more. Take it out of the list.`);
    wrong++;
  }
  for (const file of files) {
    const found = is.exec(but.some((end) => file.endsWith(end)) ? "" : readFileSync(file, "utf8"));
    if (!found) continue;
    console.error(`${file}:${found.input.slice(0, found.index).split("\n").length}: ${why}`);
    wrong++;
  }
}
process.exitCode = wrong > 0 ? 1 : 0;

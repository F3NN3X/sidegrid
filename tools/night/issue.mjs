// What a night leaves behind: a red one opens one issue, or writes under the one that is open, and the next green one closes it.
//   node tools/night/issue.mjs     in the last job of .github/workflows/nightly.yml, with the token of that run
import { execFileSync } from "node:child_process";

/** In the body of the night's issue, and seen by nobody: its title can be changed, and another can have one like it. */
const MARK = "<!-- sidegrid-night -->";
const RED = ["failure", "cancelled", "timed_out"];
/** How many lines of what failed are told. */
const LINES = 15;
/** What a line says when something is wrong. */
const WRONG = /\bFAILED\b|^ERROR |panicked at|^error(\[\w+\])?:|\b\w*Error:|^\s+\d+\) |✘|✗/;

/** `body` is sent as JSON, and then it is a POST or what `method` says. A log comes as text. */
function gh(path, body, method = body ? "POST" : "GET") {
  const args = ["api", path, "--method", method, ...(body ? ["--input", "-"] : [])];
  const run = (more) =>
    execFileSync("gh", [...args, ...more], {
      encoding: "utf8",
      input: body && JSON.stringify(body),
      maxBuffer: 1 << 28,
    });
  if (!path.endsWith("/logs")) return JSON.parse(run([]));
  // A newer gh gives no colours of a terminal unless it is told to, and an older one doesn't know the word.
  try {
    return run(["--allow-escape-sequences"]);
  } catch {
    return run([]);
  }
}

/** The first lines of what failed, of a job's log: from the first that says so in the step that failed, or else its last ones. */
export function failedLines(log) {
  const all = log
    // biome-ignore lint/suspicious/noControlCharactersInRegex: the colours a terminal gets
    .replace(/\u001b\[[\d;]*m/g, "")
    .split(/\r?\n/)
    .map((line) => line.replace(/^\uFEFF?\d{4}-\d\d-\d\dT[\d:.]+Z /, ""));
  const end = all.findIndex((line) => line.startsWith("##[error]"));
  const upTo = end < 0 ? all : all.slice(0, end + 1);
  const step = upTo.slice(upTo.findLastIndex((line) => line.startsWith("##[group]Run ")) + 1);
  const at = step.findIndex((line) => WRONG.test(line));
  const some = at < 0 ? step.filter((line) => line.trim()).slice(-LINES) : step.slice(at, at + LINES);
  // Nothing in it ends the block it is put in.
  return some.map((line) => line.slice(0, 200).replaceAll("```", "'''")).join("\n");
}

export function tell({ GITHUB_REPOSITORY, GITHUB_RUN_ID, GITHUB_SERVER_URL, GITHUB_SHA }, api = gh, now = new Date()) {
  const repo = `repos/${GITHUB_REPOSITORY}`;
  const run = `${GITHUB_SERVER_URL}/${GITHUB_REPOSITORY}/actions/runs/${GITHUB_RUN_ID}`;
  const red = api(`${repo}/actions/runs/${GITHUB_RUN_ID}/jobs?per_page=100`).jobs.filter((job) =>
    RED.includes(job.conclusion),
  );
  const open = api(`${repo}/issues?state=open&creator=github-actions%5Bbot%5D&per_page=100`).find(
    (issue) => issue.body?.includes(MARK) && !issue.pull_request,
  );
  if (red.length === 0) {
    if (!open) return;
    api(`${repo}/issues/${open.number}/comments`, { body: `Green again: ${run}` });
    api(`${repo}/issues/${open.number}`, { state: "closed" }, "PATCH");
    return;
  }
  const day = now.toLocaleDateString("en-GB", { day: "numeric", month: "long", timeZone: "Europe/Oslo" });
  const parts = red.map((job) => {
    let lines;
    try {
      lines = failedLines(api(`${repo}/actions/jobs/${job.id}/logs`));
    } catch {
      lines = "Its log can't be read.";
    }
    const step = job.steps?.find((one) => RED.includes(one.conclusion))?.name;
    const how = job.conclusion === "failure" ? "" : ` (${job.conclusion}: out of time, or stopped)`;
    return `**${job.name}**${how}${step ? `, at "${step}"` : ""}: ${job.html_url}\n\n\`\`\`\n${lines}\n\`\`\``;
  });
  const body = [`The night of ${day} on ${GITHUB_SHA}: ${run}`, ...parts].join("\n\n");
  if (open) api(`${repo}/issues/${open.number}/comments`, { body });
  else api(`${repo}/issues`, { title: `The night of ${day} failed`, body: `${body}\n\n${MARK}` });
}

if (import.meta.main) tell(process.env);

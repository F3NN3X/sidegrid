// The page of `sidegrid preview`. Each drawing is in a frame that is shut in: it can't ask anybody, this page neither, and only says what it
// saw of itself. That goes to the command, which puts it into words.
const at = (id) => document.getElementById(id);
/** Milliseconds after which a drawing that says nothing hangs. */
const LONGEST = 30_000;
/** Milliseconds until a command that doesn't answer is asked again. */
const AGAIN = 1000;

const put = (tag, text, more = {}) => Object.assign(document.createElement(tag), { textContent: text, ...more });

function listOf(findings) {
  const list = document.createElement("ul");
  for (const { level, file, at: where, problem, fix } of findings) {
    const row = document.createElement("li");
    row.dataset.level = level;
    row.append(put("b", level), problem, put("span", [file, where, fix].filter(Boolean).join(" · ")));
    list.append(row);
  }
  return list;
}

/** The drawings by their place in the list. */
let shown = [];

const HANGS = {
  level: "error",
  problem: "It never came to an end.",
  fix: "Make it simpler: something in it is too much to draw.",
};
const tell = ({ node }, findings) => node.querySelector(".said").replaceChildren(listOf(findings));

/** A browser draws nothing in a frame that nobody has scrolled to. So each is loaded, and waited for, only while it is in view. */
const seen = new IntersectionObserver(
  (all) => {
    for (const { target, isIntersecting } of all) {
      const one = shown.find(({ frame }) => frame === target);
      if (!one) continue;
      clearTimeout(one.timer);
      if (!isIntersecting || one.isDone) continue;
      if (!one.isLoaded) target.src = `/draw/${one.address}`;
      one.isLoaded = true;
      one.timer = setTimeout(() => tell(one, [HANGS]), LONGEST);
    }
  },
);

function madeNode() {
  const [node, box, frame] = ["article", "div", "iframe"].map((tag) => document.createElement(tag));
  frame.setAttribute("sandbox", "allow-scripts");
  Object.assign(box, { className: "drawing", tabIndex: 0 });
  box.append(frame);
  node.append(put("h2", ""), put("div", "", { className: "said" }), box);
  return node;
}

function draw({ drawn, drawings }) {
  for (const { timer } of shown) clearTimeout(timer);
  seen.disconnect();
  shown = drawings.map(({ title, width, height }, i) => {
    // The one that is there goes on until the next one is loaded, and the page doesn't jump.
    const node = shown[i]?.node ?? madeNode();
    const frame = node.querySelector("iframe");
    node.querySelector("h2").textContent = title;
    frame.title = title;
    [frame.width, frame.height] = [width, height];
    return { node, frame, address: `${drawn}/${i}` };
  });
  // One that is put in its place again would lose what it shows.
  const nodes = shown.map(({ node }) => node);
  for (const old of [...at("all").children]) if (!nodes.includes(old)) old.remove();
  at("all").append(...nodes.filter((node) => !node.isConnected));
  for (const { frame } of shown) seen.observe(frame);
}

addEventListener("message", async ({ source, data }) => {
  const one = shown.find(({ frame }) => frame.contentWindow === source);
  if (!one || typeof data?.said !== "string") return;
  clearTimeout(one.timer);
  one.isDone = true;
  const answer = await fetch(`/told/${one.address}`, { method: "POST", body: data.said }).catch(() => undefined);
  // It can be another drawing by now.
  if (answer?.ok && shown.includes(one)) tell(one, await answer.json());
});

async function follow() {
  let [last, drawn] = [0, 0];
  for (;;) {
    try {
      const answer = await fetch(`/now?after=${last}`);
      if (!answer.ok) throw new Error(answer.statusText);
      const now = await answer.json();
      // It was started anew: its numbers begin again.
      if (now.seen < last) drawn = 0;
      last = now.seen;
      at("name").textContent = now.name;
      at("state").textContent = now.state;
      at("wrong").hidden = now.findings.length === 0;
      at("wrong").replaceChildren(listOf(now.findings));
      if (now.drawn !== drawn) draw(now);
      drawn = now.drawn;
    } catch {
      at("state").textContent = "The command has ended. Start it again to go on.";
      last = 0;
      await new Promise((done) => setTimeout(done, AGAIN));
    }
  }
}
follow();

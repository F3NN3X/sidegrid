// The pages of the made-up Themely: its buttons, a product to buy, and the question whether the app may sign in.
const safe = (text) => String(text).replace(/[&<>"']/g, (letter) => `&#${letter.charCodeAt(0)};`);

const STYLE = `
  :root { color-scheme: light dark; font: 15px/1.5 system-ui, sans-serif; }
  body { margin: 0 auto; max-width: 60rem; padding: 1.5rem 1rem; }
  h1 { font-size: 1.4rem; margin: 0; }
  h2 { font-size: 1.1rem; margin: 0; }
  p { margin: 0.25rem 0; }
  section { border: 1px solid color-mix(in srgb, currentColor 25%, transparent); border-radius: 8px; margin-top: 1rem; padding: 1rem; }
  .buttons { display: flex; flex-wrap: wrap; gap: 0.5rem; margin-top: 0.75rem; }
  button { font: inherit; min-height: 2.25rem; padding: 0 0.9rem; }
  code { overflow-wrap: anywhere; }
`;
const SCRIPT = `
  document.addEventListener("click", async ({ target }) => {
    const { press, of = "" } = target.dataset;
    if (!press) return;
    target.disabled = true;
    const answer = await fetch("/made-up/" + press + "?of=" + encodeURIComponent(of), { method: "POST" });
    if (answer.ok) return location.reload();
    target.disabled = false;
    document.querySelector("[role=status]").textContent = await answer.text();
  });
`;

const whole = (title, body) => `<!doctype html>
<html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width"><title>${safe(title)}</title>
<style>${STYLE}</style><h1>${safe(title)}</h1>${body}<p role="status"></p><script>${SCRIPT}</script></html>`;

const button = (press, says, of = "") =>
  `<button type="button" data-press="${safe(press)}" data-of="${safe(of)}">${safe(says)}</button>`;
const buttons = (...all) => `<div class="buttons">${all.join("")}</div>`;

function one(themely, own) {
  const { latest, price, id } = own;
  const pulled = own.pulled.map(({ version }) => version).join(", ");
  const isBought = themely.bought.has(id);
  return `<section><h2>${safe((latest ?? own.pulled[0]).manifest.title)}</h2>
    <p><code>${safe(id)}</code> ${latest ? safe(latest.version) : "has no version that isn't pulled"}</p>
    <p>${price ? `Costs ${price} USD, and is ${isBought ? "" : "not "}bought` : "Free"}. Downloaded ${own.downloads} times.</p>
    ${pulled && `<p>Pulled: ${safe(pulled)}</p>`}
    ${buttons(
      button("newer", "New version", id),
      button("more", "One that wants more", id),
      button("worded", "The same in other words", id),
      latest ? button("pull", `Pull ${latest.version}`, id) : "",
      button("price", price ? "Make it free" : "Give it a price", id),
      isBought ? button("refund", "Pay it back", id) : button("buy", "Buy it", id),
      button("like", themely.liked.has(id) ? "It is no favourite" : "Make it a favourite", id),
      button("mine", own.isMine ? "It isn't mine" : "It is mine", id),
      own.isDraft ? button("publish", "Show it to everybody", id) : "",
      button("limit", own.isUsedUp ? "Let it be downloaded again" : "Use up its downloads", id),
    )}</section>`;
}

export function home(themely) {
  const [{ key }, ...retired] = themely.keys;
  const others = `${retired.length} retired, ${themely.revoked.length} taken back`;
  return whole(
    "A made-up Themely",
    `<p>${themely.isAway ? "It is away: the app gets no answer." : "It answers the app."}</p>
    <section><h2>Keys and catalog</h2>
    <p>Root key: <code>${safe(themely.root.line)}</code></p>
    <p>It signs with <code>${key.keyId}</code>. ${others}. List ${themely.list.sequence}.</p>
    <p>Catalog ${themely.catalog.sequence}${themely.isOld ? ", which is past its date" : ""}.</p>
    ${buttons(
      button("rotate", "Change the key"),
      button("revoke", "Take the old key back"),
      button("again", "Sign the packages again"),
      button("old", themely.isOld ? "Make the catalog new" : "Let the catalog get old"),
      button("away", themely.isAway ? "Come back" : "Be away"),
    )}</section>
    <section><h2>Account</h2><p>Signed in: ${themely.tokens.size ? "yes" : "no"}</p>
    ${buttons(
      button("late", "Let the codes run out"),
      button("forget", "Take the sign-in back"),
      button("narrow", "Let it only download"),
    )}</section>
    <section><h2>Its packages</h2>
    <p>${themely.isAuthor ? `An author, ${safe(themely.publisher ?? "without a publisher name")}` : "No author"}${themely.isBusy ? ". It is asked too often" : ""}.</p>
    ${[...themely.submissions.values()].map((own) => `<p><code>${safe(own.id)}</code> ${safe(own.version)}: ${safe(own.status)}${own.because ? `, ${safe(own.because)}` : ""}</p>`).join("")}
    ${buttons(
      button("accept", "Say yes to what waits"),
      button("refuse", "Refuse what waits"),
      button("author", themely.isAuthor ? "Be no author" : "Be an author"),
      button("publisher", themely.publisher ? "Have no publisher name" : "Have a publisher name"),
      button("busy", themely.isBusy ? "Answer again" : "Be asked too often"),
    )}</section>
    ${[...themely.packages.values()].map((own) => one(themely, own)).join("")}`,
  );
}

export function product(themely, id) {
  const own = themely.packages.get(id);
  return own && whole("Buy on the made-up Themely", one(themely, own));
}

/** The page where the user says whether the app may sign in. */
export function device(themely, user) {
  const code = [...themely.codes.values()].find((own) => own.user === user);
  if (!code) {
    const why = user ? "<p>There is no such code. Look at it again, or get a new one in Sidegrid.</p>" : "";
    const field = '<label>The code that Sidegrid shows <input name="code" autocomplete="off" required></label>';
    return whole("Sign in", `${why}<form action="/device">${field} <button>Next</button></form>`);
  }
  if (code.said !== "authorization_pending")
    return whole("Sign in", `<p>${code.said === "yes" ? "Signed in." : "Not signed in."} Go back to Sidegrid.</p>`);
  return whole(
    "Sign in",
    `<p>Sidegrid wants to ${code.scope === "publish" ? "send packages as you. A version that asks for nothing new goes live by itself" : `download as you${code.scope.includes("library") ? ", and to see your favourites and downloads" : ""}`}. The code is <code>${safe(user)}</code>.</p>
    ${buttons(button("approve", "Yes", user), button("deny", "No", user))}`,
  );
}

// A made-up Themely on this PC, for tests and to try things by hand: node tools/themely/themely.mjs [--port <n>] <package folder>...
// It makes its keys when it starts and keeps nothing. Its own page has a button for everything that can happen there. README.md has all of
// its addresses. `--program` is for a test that cargo runs: the program that looks at the packages, which cargo has built already.
// When it is ready it prints one line: { port, address, root }.
import { createServer } from "node:http";
import { parseArgs } from "node:util";
import { listen } from "../../tests/e2e/server.mjs";
import { answer, json, missing, page } from "./answers.mjs";
import { buildProgram, MadeUp } from "./made-up.mjs";
import { device, home, product } from "./page.mjs";

const { values, positionals } = parseArgs({
  allowPositionals: true,
  options: { port: { type: "string" }, program: { type: "string" } },
});
if (positionals.length === 0) {
  console.error("usage: node tools/themely/themely.mjs [--port <n>] <package folder>...");
  process.exit(2);
}
const themely = new MadeUp(positionals, values.program ?? buildProgram());

/** What its own pages do, which goes on while it is away. */
function own(method, path, query) {
  const [, press] = /^\/made-up\/([a-z]+)$/.exec(path) ?? [];
  const of = query.get("of") ?? "";
  if (method === "POST" && ["approve", "deny"].includes(press)) {
    const code = [...themely.codes.values()].find((one) => one.user === of);
    if (!code) return missing();
    code.said = press === "approve" ? "yes" : "access_denied";
    return json({});
  }
  if (method === "POST" && press) return themely.press(press, of) ? json({}) : missing();
  if (method !== "GET") return undefined;
  if (path === "/") return page(home(themely));
  if (path === "/device") return page(device(themely, (query.get("code") ?? "").trim().toUpperCase()));
  const shown = path.startsWith("/product/") && product(themely, path.slice("/product/".length));
  return shown ? page(shown) : undefined;
}

const server = createServer(async (request, reply) => {
  try {
    const here = `http://127.0.0.1:${server.address().port}`;
    const { pathname: path, searchParams: query } = new URL(request.url, here);
    const { method, headers } = request;
    // A page from elsewhere in the browser presses no button here, also not under a name that leads to this PC.
    if (headers.host !== new URL(here).host || (headers.origin ?? here) !== here) {
      reply.writeHead(403).end();
      return;
    }
    const parts = [];
    for await (const part of request) parts.push(part);
    let given = own(method, path, query);
    if (!given && themely.isAway) return request.socket.destroy();
    if (!given) {
      const body = Buffer.concat(parts);
      const type = headers["content-type"] ?? "";
      const form = type.startsWith("multipart/form-data")
        ? await new Response(body, { headers: { "content-type": type } }).formData()
        : new URLSearchParams(type.startsWith("application/json") ? JSON.parse(body) : body.toString());
      const file = form.get("file");
      const sent = file instanceof Blob ? Buffer.from(await file.arrayBuffer()) : undefined;
      given = answer(themely, { method, path, query, headers, form, sent, here }) ?? missing();
    }
    const body = Buffer.from(given.body);
    reply.writeHead(
      given.status,
      given.status === 304 ? given.headers : { ...given.headers, "content-length": body.length },
    );
    reply.end(body);
  } catch (error) {
    console.error(error);
    if (!reply.headersSent) reply.writeHead(500);
    reply.end();
  }
});
if (values.port) await new Promise((done) => server.listen(Number(values.port), "127.0.0.1", done));
else await listen(server);
const { port } = server.address();
console.log(JSON.stringify({ port, address: `http://127.0.0.1:${port}/`, root: themely.root.line }));

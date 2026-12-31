import { writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { join } from "node:path";
import { ownServer } from "./server.mjs";

/** The sensors of a PC there never was. */
const sensor = (name, value, unit) => ({ name, value, unit });
const pc = (now) => ({
  "libre._cpu_0_cpu_total": sensor("Example 9 CPU Total", now.load, "%"),
  "libre._cpu_0_cpu_package": sensor("Package", now.temp, "°C"),
  "libre._cpu_0_cpu_package_power": sensor("Power", now.power, "W"),
  "libre._cpu_0_cores__average": sensor("Clock", now.clock, "MHz"),
  "libre._gpu_0_gpu_core_load": sensor("Example 40 GPU Core", now.graphics, "%"),
  "libre._gpu_0_gpu_core": sensor("Core", 58, "°C"),
  "libre._gpu_0_gpu_memory_total": sensor("Memory", 16_384, "MB"),
  "system.ram.load": sensor("Memory", 47, "%"),
  "libre._net_0_download_speed": sensor("Ethernet Download Speed", now.down, "B/s"),
  "libre._net_0_upload_speed": sensor("Ethernet Upload Speed", 312_000, "B/s"),
  // One that is there only once it was switched on.
  ...(now.pump && { "libre.pump_0": sensor("Example pump", now.pump, "W") }),
});

/** Everything in a card, each with a mark; and how many of them there still are. Both run in the page. */
export const mark = (node) => {
  const all = [...node.querySelectorAll("*")];
  for (const one of all) one.marked = true;
  return all.length;
};
export const marked = (node) => [...node.querySelectorAll("*")].filter((one) => one.marked).length;

/** The server on a scratch folder, with made-up sensors that the test changes in `now`, or with others. */
export async function madeUpPc(sensors = pc) {
  const now = { load: 42, temp: 61, power: 88, clock: 4650, graphics: 71, down: 6_400_000 };
  const server = ownServer("clock,sensor-api");
  const api = createServer((_, answer) => {
    answer.setHeader("content-type", "application/json");
    answer.end(JSON.stringify({ sensors: sensors(now) }));
  });
  await new Promise((done) => api.listen(0, "127.0.0.1", done));
  const address = `http://127.0.0.1:${api.address().port}`;
  const settings = { format: 1, units: { clock: "24", date: "en-GB" }, network: { data: { address } } };
  writeFileSync(join(server.folder, "state/settings.json"), JSON.stringify(settings));
  let token = "";
  let saved;
  return {
    now,
    server,
    async start() {
      token = await server.start();
      return token;
    },
    /** Asks the server as the app does. */
    async ask(method, path, body, more = {}) {
      const headers = { authorization: `Bearer ${token}`, "content-type": "application/json", ...more };
      const answer = await fetch(server.display() + path, { method, headers, body: body && JSON.stringify(body) });
      if (!answer.ok) throw new Error(`${method} ${path}: ${answer.status} ${await answer.text()}`);
      return answer;
    },
    /** Saves the screen `desk` over what was saved here last. */
    async put(screen) {
      const etag = saved ? { "if-match": saved } : { "if-none-match": "*" };
      saved = (await this.ask("PUT", "api/files/screens/desk", screen, etag)).headers.get("etag");
    },
    /** Lets in the display that shows this code. */
    letIn(code, title, screen) {
      return this.ask("POST", "api/displays/pair", { code, title, screen });
    },
    async remove() {
      await server.remove();
      api.close();
    },
  };
}

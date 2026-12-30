import { createHash } from "node:crypto";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { listen } from "./listen.mjs";

/** One frame with a text, short enough for a length in two bytes. */
function framed(text) {
  const body = Buffer.from(text);
  const head = body.length < 126 ? [0x81, body.length] : [0x81, 126, body.length >> 8, body.length & 255];
  return Buffer.concat([Buffer.from(head), body]);
}

/** The first text of what a client sent, and what is left. Undefined: there is more to come. */
function unframed(all) {
  if (all.length < 2) return undefined;
  const is = all[1] & 127;
  const from = is === 126 ? 4 : 2;
  if (all.length < from + 4) return undefined;
  const [length, body] = [is === 126 ? all.readUInt16BE(2) : is, from + 4];
  if (all.length < body + length) return undefined;
  const text = all.subarray(body, body + length).map((byte, i) => byte ^ all[from + (i % 4)]);
  return { isText: (all[0] & 15) === 1, text: text.toString(), rest: all.subarray(body + length) };
}

/**
 * Wave Link with one channel. `local` is a folder for LOCALAPPDATA, where its file says the port: a server that has it never finds the
 * real one.
 */
export async function madeUpWaveLink() {
  const channel = { id: "PCM_OUT_01_V_12", name: "Music channel", level: 0.7, isMuted: false };
  const answers = {
    getChannels: () => ({ channels: [channel] }),
    getMixes: () => ({ mixes: [] }),
    getInputDevices: () => ({ inputDevices: [] }),
    setChannel: ({ level = channel.level }) => {
      channel.level = level;
      return {};
    },
  };
  const server = createServer();
  const sockets = new Set();
  server.on("upgrade", ({ headers }, socket) => {
    sockets.add(socket);
    const key = `${headers["sec-websocket-key"]}258EAFA5-E914-47DA-95CA-C5AB0DC85B11`;
    const accept = createHash("sha1").update(key).digest("base64");
    const lines = ["HTTP/1.1 101 Switching Protocols", "Upgrade: websocket", "Connection: Upgrade"];
    socket.write(`${[...lines, `Sec-WebSocket-Accept: ${accept}`].join("\r\n")}\r\n\r\n`);
    socket.on("error", () => {});
    let all = Buffer.alloc(0);
    socket.on("data", (more) => {
      all = Buffer.concat([all, more]);
      for (let one = unframed(all); one; one = unframed(all)) {
        all = one.rest;
        if (!one.isText) continue;
        const { id, method, params } = JSON.parse(one.text);
        socket.write(framed(JSON.stringify({ jsonrpc: "2.0", id, result: answers[method]?.(params) ?? {} })));
      }
    });
  });
  await listen(server);
  const local = mkdtempSync(join(tmpdir(), "sidegrid-local-"));
  const folder = join(local, "Packages/Elgato.WaveLink_g54w8ztgkx496/LocalState");
  mkdirSync(folder, { recursive: true });
  writeFileSync(join(folder, "ws-info.json"), JSON.stringify({ port: server.address().port }));
  return {
    channel,
    local,
    remove() {
      for (const socket of sockets) socket.destroy();
      server.close();
      rmSync(local, { recursive: true, force: true });
    },
  };
}

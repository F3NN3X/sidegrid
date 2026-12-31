// A PNG put together by hand, for the made-up pictures of the tools and the tests.
import { crc32, deflateSync } from "node:zlib";

function part(kind, data) {
  const body = Buffer.concat([Buffer.from(kind), data]);
  const [size, sum] = [Buffer.alloc(4), Buffer.alloc(4)];
  size.writeUInt32BE(data.length);
  sum.writeUInt32BE(crc32(body));
  return Buffer.concat([size, body, sum]);
}

/**
 * A picture of this size from its rows, each with its filter byte in front. `kind` is PNG's colour type: 2 is without what lets through,
 * 6 with it. `how` is for deflate.
 */
export function png(width, height, kind, rows, how) {
  const head = Buffer.alloc(13);
  head.writeUInt32BE(width, 0);
  head.writeUInt32BE(height, 4);
  head.set([8, kind], 8);
  const begin = Buffer.from([0x89, 0x50, 0x4e, 0x47, 13, 10, 26, 10]);
  const data = part("IDAT", deflateSync(rows, how));
  return Buffer.concat([begin, part("IHDR", head), data, part("IEND", Buffer.alloc(0))]);
}

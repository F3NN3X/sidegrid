// Which device of the PC a sensor is of, when its label begins with the name of one: "Ryzen 9 9950X CPU Total". Pure.

/** What begins the name of a reading. The words before it are the device. */
const READS = new Set(
  (
    "cpu gpu d3d soc memory fan fans pump temperature temp hot hotspot load power voltage vcore clock clocks bus package " +
    "used available total free read write data download upload network life space activity throughput capacity frame"
  ).split(" "),
);
/** A core is a reading with one of these behind it, and else a part of a name: Core i9. */
const OF_CORES = /^([#(]|max|average|total|temperature|clock|voltage|load|power|min)/i;

function isReading(word: string, next: string | undefined): boolean {
  const small = word.toLowerCase();
  if (small === "core" || small === "cores") return next === undefined || OF_CORES.test(next);
  return READS.has(small);
}

/** How many of these words are the device. 0: none. */
const lengthOf = (words: readonly string[]) =>
  Math.max(
    words.findIndex((word, i) => i > 0 && !isReading(words[0] as string, words[1]) && isReading(word, words[i + 1])),
    0,
  );

/** The device of each label that has one. One that only a single label begins with isn't taken for a device. */
export function devicesOf(labels: readonly string[]): Map<string, string> {
  const all = new Map<string, string[][]>();
  for (const label of new Set(labels)) {
    const words = label.split(" ");
    const device = words.slice(0, lengthOf(words)).join(" ");
    if (device) all.set(device, [...(all.get(device) ?? []), words]);
  }
  const devices = new Map<string, string>();
  const found = new Set<string>();
  for (const [device, own] of all) {
    if (own.length < 2) continue;
    // "Virtual Memory Used": all of them go on with the same word, so that is of the name too.
    let end = device.split(" ").length;
    const isShort = end === 1;
    while (isShort && own.every((words) => words.length > end + 1 && words[end] === own[0]?.[end])) end += 1;
    const name = own[0]?.slice(0, end).join(" ") as string;
    found.add(name);
    for (const words of own) devices.set(words.join(" "), name);
  }
  // Once it is one, whatever begins with its name is of it, also with a reading that has no name here.
  const longest = [...found].sort((a, b) => b.length - a.length);
  for (const label of new Set(labels)) {
    const name = devices.has(label) ? undefined : longest.find((name) => label.startsWith(`${name} `));
    if (name) devices.set(label, name);
  }
  return devices;
}

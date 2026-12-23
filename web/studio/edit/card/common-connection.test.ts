import { expect, it } from "vitest";
import type { Card, Widget } from "../../../formats/types.ts";
import { kindOf } from "./common-connection.tsx";

it("tells the kind by the commands of the widget, else by the connection of the card, and else not", () => {
  const command = (name: string, connection: string) => ({
    ...{ name: `pkg.acme.nas.*.${name}`, of: "acme.nas", connection },
    command: { title: name },
  });
  const own = (id: string, kind: string) => ({ id, name: id, of: "pkg.acme.nas", kind });
  const around = {
    can: [command("wake", "box"), command("mount", "share")],
    connections: [own("cellar", "box"), own("films", "share")],
  };
  const doc = (...names: string[]) =>
    ({ view: { col: names.map((name) => ({ tap: { do: `this.${name}` } })) } }) as unknown as Widget;
  const kind = (card: Partial<Card>, widget: Widget) => kindOf(around, "pkg.acme.nas", card as Card, widget);
  expect(kind({ connection: "cellar" }, doc("mount"))).toBe("share");
  expect(kind({ connection: "cellar" }, doc())).toBe("box");
  expect(kind({ connection: "films" }, doc("wake", "mount"))).toBe("share");
  expect(kind({}, doc())).toBeUndefined();
});

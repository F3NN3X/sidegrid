import { expect, it } from "vitest";
import { csvOf } from "./csv.ts";

it("no text in the saved history is run by a spreadsheet", () => {
  const rows = [['=HYPERLINK("x")', "+1", "-5 °C", "@a", "\tb", 'say "hi", then\ngo']];
  expect(csvOf(rows, ",")).toBe(
    '\uFEFF"\'=HYPERLINK(""x"")","\'+1","\'-5 °C","\'@a","\'\tb","say ""hi"", then\ngo"\r\n',
  );
});

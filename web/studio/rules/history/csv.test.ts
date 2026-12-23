import { expect, it } from "vitest";
import { csvOf, separatorOf } from "./csv.ts";

it("no text in the saved history is run by a spreadsheet", () => {
  const rows = [['=HYPERLINK("x")', "+1", "-5 °C", "@a", "\tb", 'say "hi", then\ngo']];
  expect(csvOf(rows, ",")).toBe(
    '\uFEFF"\'=HYPERLINK(""x"")","\'+1","\'-5 °C","\'@a","\'\tb","say ""hi"", then\ngo"\r\n',
  );
});

it("parts the columns so that the spreadsheet of the same PC finds them", () => {
  expect(csvOf([["a, b", "c;d"]], separatorOf("nb-NO"))).toBe('\uFEFF"a, b";"c;d"\r\n');
  expect(["de-DE", "en-US", "ja-JP"].map(separatorOf)).toEqual([";", ",", ","]);
});

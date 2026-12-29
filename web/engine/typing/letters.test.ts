import { expect, test } from "vitest";
import { lettersOf, nameOf, signs } from "./letters";

const said = (language: string) => lettersOf(language)?.own.map((line) => line.join(""));

test("a language has its own arrangement and letters", () => {
  expect(said("nb-NO")).toEqual(["qwertyuiopå", "asdfghjkløæ", "zxcvbnm"]);
  expect(said("de-DE")?.[0]).toBe("qwertzuiopü");
  expect(said("fr-FR")?.[0]).toBe("azertyuiop");
  expect(said("fr-CA")?.[0]).toBe("qwertyuiop");
  expect(said("sr-Cyrl-RS")?.[0]).toBe("љњертзуиопш");
  expect(said("sr-Latn-RS")?.[0]).toBe("qwertzuiopš");
  expect(said("id-ID")?.[0]).toBe("qwertyuiop");
  expect(said("no language")?.[0]).toBe("qwertyuiop");
  // Those of the language are on the first of the others.
  expect(lettersOf("pl-PL")?.more[0][0].slice(0, 9).join("")).toBe("ąćęłńóśźż");
});

test("where there are no letters for how a language is written, nobody gets others", () => {
  for (const language of ["ja-JP", "ar-SA", "ko-KR", "he-IL", "zh-CN", "hi-IN", "th-TH"])
    expect(lettersOf(language), language).toBeUndefined();
  expect(nameOf("ja-JP")).toBe("Japanese");
});

test("no line is longer than a small display has room for, and no letter is there twice", () => {
  const all = "nb nn da sv fi de de-CH fr es pt ca sl tr is et ru uk be bg sr-Cyrl mk el en it hu cs".split(" ");
  for (const language of all) {
    const letters = lettersOf(language);
    for (const lines of [letters?.own ?? [], ...(letters?.more ?? []), signs]) {
      expect(lines.length, language).toBeLessThanOrEqual(3);
      expect(Math.max(...lines.map((line) => line.length)), language).toBeLessThanOrEqual(11);
      expect(new Set(lines.flat()).size, language).toBe(lines.flat().length);
    }
    const latin = (letters?.latin ?? letters?.own)?.flat().join("") ?? "";
    for (const letter of "abcdefghijklmnopqrstuvwxyz") expect(latin, language).toContain(letter);
  }
});

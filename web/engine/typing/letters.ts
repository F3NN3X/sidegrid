// Which letters the keys on a display have: the arrangement of a language, and the letters that aren't on it.

/** Three lines of letters, each letter as it is typed. */
export type Lines = readonly string[][];

export interface Letters {
  /** The arrangement of the language. */
  own: Lines;
  /** Latin letters, where the language has others: names of songs are often in those. */
  latin?: Lines;
  /** All with an accent, those of the language first. One set of lines after the other. */
  more: readonly Lines[];
}

const lines = (text: string): Lines => text.split(" ").map((line) => [...line]);

const QWERTY = lines("qwertyuiop asdfghjkl zxcvbnm");
const QWERTZ = lines("qwertzuiop asdfghjkl yxcvbnm");
const AZERTY = lines("azertyuiop qsdfghjklm wxcvbnéèàç");
const GERMAN = lines("qwertzuiopü asdfghjklöä yxcvbnmß");
const SWISS = lines("qwertzuiopü asdfghjklöä yxcvbnméèà");
const NORWEGIAN = lines("qwertyuiopå asdfghjkløæ zxcvbnm");
const DANISH = lines("qwertyuiopå asdfghjklæø zxcvbnm");
const SWEDISH = lines("qwertyuiopå asdfghjklöä zxcvbnm");
const SPANISH = lines("qwertyuiop asdfghjklñ zxcvbnm");
const PORTUGUESE = lines("qwertyuiop asdfghjklç zxcvbnm");
const SLOVENE = lines("qwertzuiopš asdfghjklčć yxcvbnmžđ");

/** By the language, or by it and its country. What isn't here and is written in Latin letters has QWERTY. */
const LATIN: Record<string, Lines> = {
  ...{ nb: NORWEGIAN, nn: NORWEGIAN, no: NORWEGIAN, da: DANISH, fo: DANISH, sv: SWEDISH, fi: SWEDISH },
  ...{ de: GERMAN, "de-CH": SWISS, "de-LI": SWISS, "fr-CH": SWISS, "it-CH": SWISS },
  ...{ fr: AZERTY, "fr-CA": QWERTY, "nl-BE": AZERTY },
  ...{ es: SPANISH, gl: SPANISH, eu: SPANISH, ca: PORTUGUESE, pt: PORTUGUESE },
  ...{ cs: QWERTZ, sk: QWERTZ, hu: QWERTZ, sl: SLOVENE, hr: SLOVENE, bs: SLOVENE, sr: SLOVENE },
  tr: lines("qwertyuıopğ asdfghjklşi zxcvbnmöçü"),
  is: lines("qwertyuiopð asdfghjklæö zxcvbnmþ"),
  et: lines("qwertyuiopü asdfghjklöä zxcvbnmõ"),
};
const OTHERS: Record<string, Lines> = {
  ru: lines("йцукенгшщзх фывапролджэ ячсмитьбюъё"),
  uk: lines("йцукенгшщзх фівапролджє ячсмитьбюїґ"),
  be: lines("йцукенгшўзх фывапролджэ ячсмітьбюё"),
  bg: lines("уеишщксдзц ьяаожгтнвмч юйъэфхпрлб"),
  sr: lines("љњертзуиопш асдфгхјклчћ џцвбнмђж"),
  mk: lines("љњертѕуиопш асдфгхјклчќ зџцвбнмѓж"),
  el: lines("ςερτυθιοπ ασδφγηξκλ ζχψωβνμ"),
};

/** The letters of a language that aren't on its arrangement. */
const FIRST: Record<string, string> = {
  ...{ fr: "êâîôûëïüùœæÿ", it: "àèéìòù", es: "áéíóúü", ca: "àéèíïóòúü", pt: "ãõáéíóúâêôà", nl: "ëïéèöüóá" },
  ...{ pl: "ąćęłńóśźż", cs: "ěščřžýáíéúůďťňó", sk: "áäčďéíĺľňóôŕšťúýž", hu: "áéíóöőúüű", ro: "ăâîșț" },
  ...{ lt: "ąčęėįšųūž", lv: "āčēģīķļņšūž", is: "áéíóúý", cy: "âêîôûŵŷ", ga: "áéíóú", sq: "çë", mt: "ċġħż" },
  ...{ vi: "ăâđêôơưáàảãạéèẻẽẹíìỉĩịóòỏõọúùủũụýỳỷỹỵ", de: "éèàâêç", sv: "éàü", nb: "éèêóòôäöü", da: "éäöü" },
};
const ACCENTS = "áàâäãåāăąæçćčďđðéèêëēėęěģíìîïīįıķłļľñńņňóòôöõőøœŕřßśšşșťțþúùûüūůűųýÿźżž";
const CYRILLIC = "ёъыэіїєґўђћљњџјѓќѕәғқңөұүһ";
const GREEK = "άέήίόύώϊϋΐΰ";

/** How many fit in a line, and how many lines there are. */
const [WIDE, HIGH] = [10, 3];

/** In sets of lines, each letter once. */
function sets(...all: string[]): Lines[] {
  const letters = [...new Set(all.join(""))];
  const cut = <T>(from: T[], by: number) =>
    Array.from({ length: Math.ceil(from.length / by) }, (_, i) => from.slice(i * by, (i + 1) * by));
  return cut(cut(letters, WIDE), HIGH);
}

/** Digits, and the signs that are in names. */
export const signs: Lines = [[..."1234567890"], [..."-'&.,!?/:+"], [...'"()#@*$€%=']];

/** The letters for a language such as `nb-NO`. Undefined: there are none for how it is written. */
export function lettersOf(language: string): Letters | undefined {
  const { language: short, script, region } = whole(language);
  if (script === "Latn") {
    const own = LATIN[`${short}-${region}`] ?? LATIN[short] ?? QWERTY;
    const on = new Set(own.flat());
    const more = [...`${FIRST[short] ?? ""}${ACCENTS}`].filter((letter) => !on.has(letter));
    return { own, more: sets(more.join("")) };
  }
  if (script === "Cyrl") return { own: OTHERS[short] ?? OTHERS.ru, latin: QWERTY, more: sets(CYRILLIC, ACCENTS) };
  if (script === "Grek") return { own: OTHERS.el, latin: QWERTY, more: sets(GREEK, ACCENTS) };
  return undefined;
}

/** With the script and the country it usually has. What is no language is taken as English. */
function whole(language: string) {
  try {
    return new Intl.Locale(language).maximize();
  } catch {
    return new Intl.Locale("en-US").maximize();
  }
}

/** What a language is called in English. */
export function nameOf(language: string): string {
  try {
    return new Intl.DisplayNames(["en"], { type: "language" }).of(whole(language).language) ?? language;
  } catch {
    return language;
  }
}

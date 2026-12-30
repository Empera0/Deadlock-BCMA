/**
 * Turkish endings on numbers. A number's ending follows how the number is said: 7'sinde (yedisinde) but 3'ünde
 * (üçünde) and 10'unda (onunda). A Turkish text asks for one by writing the ending as it is for 7 after the part's
 * name, "{n'sinde}", and the number that comes there gets its own.
 */

const ONES = ["sıfır", "bir", "iki", "üç", "dört", "beş", "altı", "yedi", "sekiz", "dokuz"];
const TENS = ["", "on", "yirmi", "otuz", "kırk", "elli", "altmış", "yetmiş", "seksen", "doksan"];

/** The last word said in a whole number: "yüz" of 300, "kırk" of 1.240. */
function lastWord(digits: string): string {
  const n = digits.replace(/^0+(?=\d)/, "");
  if (n === "0") return ONES[0];
  const zeros = /0*$/.exec(n)![0].length;
  if (zeros === 0) return ONES[Number(n.slice(-1))];
  if (zeros === 1) return TENS[Number(n.slice(-2, -1))];
  if (zeros === 2) return "yüz";
  return zeros < 6 ? "bin" : "milyon";
}

/** A number, written the Turkish way ("1.240", "4,5", "%43"), with an ending named by its form for 7. */
export function withEnding(number: string, ending: string): string {
  // After a decimal comma, or the colon of a clock, what is said last is the part behind it.
  const said = /(\d[\d.]*)\D*$/.exec(number)?.[1].replace(/\./g, "");
  if (!said) return number;
  const word = lastWord(said);
  const last = word.replace(/[^aeıioöuü]/g, "").slice(-1);
  const open = /[aeıioöuü]$/.test(word);
  const back = "aıou".includes(last);
  // The two vowels an ending can have: ı, i, u or ü, and a or e.
  const high = back ? ("ou".includes(last) ? "u" : "ı") : "öü".includes(last) ? "ü" : "i";
  const low = back ? "a" : "e";
  const hard = /[çfhkpsşt]$/.test(word);
  const forms: Record<string, string> = {
    si: (open ? "s" : "") + high,
    sini: (open ? "s" : "") + high + "n" + high,
    sinde: (open ? "s" : "") + high + "nd" + low,
    sinden: (open ? "s" : "") + high + "nd" + low + "n",
    sine: (open ? "s" : "") + high + "n" + low,
    sinin: (open ? "s" : "") + high + "n" + high + "n",
    yi: (open ? "y" : "") + high,
    ye: (open ? "y" : "") + low,
    nin: (open ? "n" : "") + high + "n",
    de: (hard ? "t" : "d") + low,
    den: (hard ? "t" : "d") + low + "n",
  };
  return forms[ending] === undefined ? number : `${number}'${forms[ending]}`;
}

/** A template's part with an ending asked for: "{n'sinde}", or a plain "{n}". */
export const PART = /\{(\w+)(?:'(\p{L}+))?\}/gu;

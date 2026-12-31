import type { Texts } from "../../languages";
import { SENTENCES, STARTS, WORDS } from "./engine";
import game from "./game.json";
import { UI } from "./ui";

export default {
  ui: UI,
  sentences: SENTENCES,
  words: WORDS,
  starts: STARTS,
  game,
  grammar: {
    percent: "{n}\u00a0%",
    units: { s: "\u00a0s", m: "\u00a0m", "/s": "/s", "m/s": "\u00a0m/s", "HP/s": "\u00a0PV/s", x: "×", deg: "°", " scaling": " de multiplicateur", "/stack": "/charge", " / meter": " / mètre" },
    between: { " and ": " et ", " or ": " ou ", ":": "\u00a0:", ";": "\u00a0;", "; ": "\u00a0; " },
    owned: "{own} de {owner}",
    // "de" and "que" before a vowel, and names that take an article ("Le Portier", "Roi des rats") behind "de" or "à".
    joined: (text) =>
      text
        .replace(/(?<![\p{L}'’])(d|(?:jus|lors|puis)?qu)e (?=[aeiouàâéèêëîïôûœ])/giu, "$1'")
        .replace(/(?<!\p{L})de (?:Le (?=\p{Lu})|(?=Roi des rats))/gu, "du ")
        .replace(/(?<!\p{L})à (?:Le (?=\p{Lu})|(?=Roi des rats))/gu, "au "),
  },
} satisfies Texts;

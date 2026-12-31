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
    units: { s: "\u00a0s", m: "\u00a0m", "/s": "/s", "m/s": "\u00a0m/s", "HP/s": "\u00a0de vida/s", x: "×", deg: "°", " scaling": " de multiplicador", "/stack": "/acumulación", " / meter": " / metro" },
    between: { " and ": " y ", " or ": " o " },
    owned: "{own} de {owner}",
    // "y" and "o" before a word, or a number, that starts with the same sound: "7 u 8", for "ocho".
    joined: (text) => text.replace(/ y (?=h?i(?!e))/gi, " e ").replace(/ o (?=h?o|8|11(?!\d))/gi, " u "),
  },
} satisfies Texts;

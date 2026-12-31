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
    percent: "{n}%",
    units: { s: "\u00a0s", m: "\u00a0m", "/s": "/s", "m/s": "\u00a0m/s", "HP/s": "\u00a0de vida/s", x: "×", deg: "°", " scaling": " de multiplicador", "/stack": "/acúmulo", " / meter": " / metro" },
    between: { " and ": " e ", " or ": " ou " },
    owned: "{own} de {owner}",
  },
} satisfies Texts;

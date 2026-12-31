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
    units: { s: "\u00a0сек", m: "\u00a0м", "/s": "/сек", "m/s": "\u00a0м/с", "HP/s": "\u00a0HP/сек", x: "×", deg: "°", " scaling": " к множителю", "/stack": "/стак", " / meter": " / метр", k: "к" },
    between: { " and ": " и ", " or ": " или " },
    owned: "{own} ({owner})",
  },
} satisfies Texts;

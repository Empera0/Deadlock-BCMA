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
    percent: "%{n}",
    units: { s: " sn", m: " m", "/s": "/sn", "m/s": " m/sn", "HP/s": " sağlık/sn", x: "×", deg: "°", " scaling": " ölçekleme", "/stack": "/yığın", " / meter": " / metre" },
    between: { " and ": " ve ", " or ": " ya da " },
    owned: "{own} ({owner})",
  },
} satisfies Texts;

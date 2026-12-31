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
    units: { s: "秒", m: "米", "/s": "/秒", "m/s": "米/秒", "HP/s": "生命/秒", x: "×", deg: "°", " scaling": "增强系数", "/stack": "/层", " / meter": "/米" },
    between: { " and ": "和", " or ": "或", ", ": "、", ",": "，", "; ": "；", " ": "", ".": "。", ";": "；", ":": "：", " (": "（", ")": "）" },
    owned: "{owner}的{own}",
    inside: (text) => text,
  },
} satisfies Texts;

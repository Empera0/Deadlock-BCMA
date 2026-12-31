import type { Texts } from "../../languages";
import { SENTENCES, STARTS, WORDS } from "./engine";
import game from "./game.json";
import { UI } from "./ui";

/** Words that start a sentence without being nouns. */
const SMALL =
  /^(?:D(?:er|ie|as|en|em|es|ein|eine|einen|einem|einer|eines|u|ich|ir|ort|anach|ann|avon|afür|abei|adurch|amit|ass|iese|ieser|ieses|iesen|iesem)|E(?:in|ine|inen|inem|iner|ines|r|s|uer|rst|twa|benso|inmal)|K(?:ein|eine|einen|einem|einer|aum)|S(?:ie|ich|ein|eine|einen|einem|einer|o|obald|olange|ehr|onst|chon|tatt)|I(?:hr|hre|hren|hrem|hrer|hnen|hm|hn|n|m|mmer|st)|M(?:it|ehr|an|eist|eistens|ein|anchmal|indestens)|W(?:enn|eil|er|as|ie|o|eniger|ährend|ird|ar|aren|irkt)|N(?:ach|ur|icht|ie|och|ahe|eben)|A(?:n|m|uf|us|ls|lle|lles|ber|uch|ußerhalb|b)|B(?:ei|eim|is|raucht|esser|esonders)|V(?:or|on|om|iel|iele)|F(?:ür|ast|rüh|rüher)|G(?:egen|ut|enau|ibt)|H(?:at|atte|ier|inter|och|öchstens)|U(?:nd|nter|m)|Z(?:u|um|ur|wei|wischen)|Ü(?:ber)|O(?:der|hne|b|ft)|J(?:ede|eder|edes|eden|edem|e)|L(?:eicht|ange|ange|änger)|R(?:und))(?=[\s,])/;

export default {
  ui: UI,
  sentences: SENTENCES,
  words: WORDS,
  starts: STARTS,
  game,
  grammar: {
    percent: "{n}\u00a0%",
    units: { s: "\u00a0s", m: "\u00a0m", "/s": "/s", "m/s": "\u00a0m/s", "HP/s": "\u00a0LP/s", x: "×", deg: "°", " scaling": " Skalierung", "/stack": "/Instanz", " / meter": " / Meter" },
    between: { " and ": " und ", " or ": " oder " },
    owned: "{own} von {owner}",
    // Nouns keep their capital: only a word that isn't one gets a small letter.
    inside: (text) => (SMALL.test(text) ? text.charAt(0).toLowerCase() + text.slice(1) : text),
  },
} satisfies Texts;

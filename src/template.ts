import { withEnding } from "./turkish";

/**
 * Texts with parts to fill in: "You died {n} times." A part can ask for more than its value:
 *
 *  - `{n|матч|матча|матчей}`: the form of a word that goes with the number `n`, for languages that need one. Two forms
 *    are for one and for more, three are the Slavic ones: 1, 2 to 4, and 5 or more. A decimal takes the second.
 *  - `{n'sinde}`: the number with a Turkish ending (turkish.ts).
 */
const PART = /\{(\w+)(?:'(\p{L}+)|\|([^{}]*))?\}/gu;

/** Fills a text's parts. `value` gives a part as it is written, or undefined to leave it as it stands; `count` gives
 *  the number behind it. */
export function fill(text: string, rules: Intl.PluralRules, value: (name: string) => string | undefined, count: (name: string) => number): string {
  return text.replace(PART, (all, name: string, ending?: string, forms?: string) => {
    if (forms !== undefined) return form(forms.split("|"), rules.select(count(name)));
    const v = value(name);
    if (v === undefined) return all;
    return ending ? withEnding(v, ending) : v;
  });
}

function form(forms: string[], kind: Intl.LDMLPluralRule): string {
  if (forms.length < 3) return (kind === "one" ? forms[0] : forms[1]) ?? forms[0];
  return kind === "one" ? forms[0] : kind === "many" ? forms[2] : forms[1];
}

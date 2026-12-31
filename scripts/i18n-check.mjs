// Checks the app's texts in every language of src/locales: each text given to t() or tn() must be in its dictionary,
// the engine's sentences must be the same in all of them, and a translation must have the parts of its English.
// `node scripts/i18n-check.mjs` exits non-zero when something is wrong; `--loose` also lists literals outside t()
// that look like words a player reads, for a look by hand.
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import ts from "typescript";

const loose = process.argv.includes("--loose");
const LOCALES = "src/locales";

/** A file's exported tables, each as pairs of [English, translation]. */
function tables(file) {
  const found = {};
  const word = (node) => (ts.isStringLiteral(node) || ts.isIdentifier(node) || ts.isNoSubstitutionTemplateLiteral(node) ? node.text : undefined);
  const source = ts.createSourceFile(file, readFileSync(file, "utf8"), ts.ScriptTarget.Latest, true);
  ts.forEachChild(source, (node) => {
    if (!ts.isVariableStatement(node)) return;
    for (const { name, initializer } of node.declarationList.declarations) {
      if (ts.isObjectLiteralExpression(initializer)) found[name.text] = initializer.properties.map((p) => [word(p.name), word(p.initializer)]);
      if (ts.isArrayLiteralExpression(initializer)) found[name.text] = initializer.elements.map((e) => e.elements.map(word));
    }
  });
  return found;
}

const languages = readdirSync(LOCALES, { withFileTypes: true })
  .filter((d) => d.isDirectory())
  .map(({ name }) => ({ name, ...tables(join(LOCALES, name, "ui.ts")), ...tables(join(LOCALES, name, "engine.ts")) }));

/** What is wrong, by language. */
const wrong = new Map(languages.map((l) => [l.name, []]));

const files = [];
const walk = (dir) => {
  for (const f of readdirSync(dir, { withFileTypes: true })) {
    const path = join(dir, f.name);
    if (f.isDirectory()) {
      if (f.name !== "locales") walk(path);
    } else if (/\.tsx?$/.test(f.name) && !f.name.endsWith(".d.ts")) files.push(path);
  }
};
walk("src");

/** The texts given to t() and tn(), with the first place of each. */
const asked = new Map();
const suspects = [];
/** Calls whose string arguments are not read by players, or are looked up already. */
const QUIET_CALLS = new Set(["startsLike", "engineText", "invoke", "call", "getItem", "setItem", "removeItem", "querySelector", "addEventListener", "removeEventListener", "dispatchEvent", "CustomEvent", "split", "join", "replace", "includes", "startsWith", "endsWith", "toLocaleString", "toLocaleDateString", "toLocaleTimeString", "padStart", "matchAll", "match", "search", "test", "log", "error", "warn", "readSetting", "writeSetting", "useSetting", "fmt", "classList"]);
const QUIET_ATTRIBUTES = new Set(["className", "key", "type", "value", "href", "src", "d", "viewBox", "fill", "stroke", "strokeWidth", "strokeLinecap", "strokeLinejoin", "role", "id", "htmlFor", "name", "lang", "rel", "target", "loading", "style", "transform", "points", "x", "y", "width", "height", "textAnchor", "dominantBaseline", "data-theme", "mode"]);
const looksRead = (text) => /[A-Za-z]{2,}/.test(text) && (/\s/.test(text.trim()) || /^[A-Z][a-z]/.test(text.trim())) && !/^[a-z_.-]+$/.test(text) && !/^(var\(|#|M\d|https?:)/.test(text.trim());

for (const file of files) {
  const text = readFileSync(file, "utf8");
  const source = ts.createSourceFile(file, text, ts.ScriptTarget.Latest, true, file.endsWith("x") ? ts.ScriptKind.TSX : ts.ScriptKind.TS);
  const where = (node) => `${file}:${source.getLineAndCharacterOfPosition(node.getStart()).line + 1}`;
  // `quiet` is on inside of what players don't read: only the calls of t() count there.
  const look = (node, quiet) => {
    const visit = (child) => look(child, quiet);
    const hush = (child) => look(child, true);
    // A table whose texts are looked up where they are shown says so in its comment.
    if (ts.isVariableStatement(node) && (ts.getLeadingCommentRanges(text, node.getFullStart()) ?? []).some((c) => text.slice(c.pos, c.end).includes("translated where shown"))) return;
    if (ts.isCallExpression(node)) {
      const name = node.expression.getText(source).split(".").pop();
      if (name === "t" || name === "tn") {
        const literals = name === "t" ? [node.arguments[0]] : [node.arguments[1], node.arguments[2]];
        for (const a of literals) {
          for (const lit of a ? literalsOf(a) : []) if (!asked.has(lit.text)) asked.set(lit.text, where(lit));
        }
        node.arguments.slice(name === "t" ? 1 : 3).forEach(visit);
        return;
      }
      if (QUIET_CALLS.has(name)) return ts.forEachChild(node, hush);
    }
    if (ts.isImportDeclaration(node) || ts.isExportDeclaration(node)) return;
    if (ts.isJsxAttribute(node) && QUIET_ATTRIBUTES.has(node.name.getText(source))) return ts.forEachChild(node, hush);
    if (ts.isBinaryExpression(node) && [ts.SyntaxKind.EqualsEqualsEqualsToken, ts.SyntaxKind.ExclamationEqualsEqualsToken].includes(node.operatorToken.kind)) return ts.forEachChild(node, hush);
    if (ts.isCaseClause(node)) return node.statements.forEach(visit);
    if (ts.isPropertyAssignment(node) && ["key", "kind", "tone", "className", "class"].includes(node.name.getText(source))) return ts.forEachChild(node, hush);
    if (quiet) return ts.forEachChild(node, visit);
    if (ts.isJsxText(node) && /[A-Za-z]{2,}/.test(node.text)) suspects.push(`${where(node)}  ${node.text.trim()}`);
    if ((ts.isStringLiteral(node) || ts.isNoSubstitutionTemplateLiteral(node)) && looksRead(node.text)) suspects.push(`${where(node)}  ${node.text}`);
    if (ts.isTemplateExpression(node)) {
      const parts = [node.head.text, ...node.templateSpans.map((s) => s.literal.text)].join(" ");
      if (/[A-Za-z]{3,}/.test(parts.replace(/\b(px|ms|s|em|rem|deg|vh|vw)\b/g, ""))) suspects.push(`${where(node)}  \`${node.getText(source).slice(1, 120)}`);
    }
    ts.forEachChild(node, visit);
  };
  look(source, false);
}

// The game data names the type of each hero.
const DATA = "src-tauri/data/snapshot.json";
for (const { hero_type } of JSON.parse(readFileSync(DATA, "utf8")).heroes) if (!asked.has(hero_type)) asked.set(hero_type, DATA);

/** The string literals a t() argument can be: a literal, or either side of a condition. */
function literalsOf(node) {
  if (ts.isStringLiteral(node) || ts.isNoSubstitutionTemplateLiteral(node)) return [node];
  if (ts.isConditionalExpression(node)) return [...literalsOf(node.whenTrue), ...literalsOf(node.whenFalse)];
  if (ts.isParenthesizedExpression(node)) return literalsOf(node.expression);
  return [];
}

/** The parts of a text ({n}, {n'sinde}, {n|матч|матча|матчей}): their names, and the forms of the last kind. */
const parts = (text) => [...text.matchAll(/\{(\w+)(?:'\p{L}+|\|([^{}]*))?\}/gu)].map((m) => ({ name: m[1], forms: m[2]?.split("|").length }));
const names = (text) => new Set(parts(text).map((p) => p.name));
/** Sentences that Turkish says without one of their parts. */
const DROPPED = new Set(tables(join(LOCALES, "tr", "engine.ts")).SENTENCES.concat(tables(join(LOCALES, "tr", "ui.ts")).UI).filter(([en, text]) => [...names(en)].some((n) => !names(text).has(n))).map(([en]) => en));

const reference = languages.find((l) => l.name === "tr");
for (const l of languages) {
  const problems = wrong.get(l.name);
  const has = new Set(l.UI.map(([en]) => en));
  for (const [text, place] of asked) if (!has.has(text)) problems.push(`missing: ${place}  ${text}`);
  // Texts that are looked up by a name from elsewhere are only known from the other languages.
  for (const table of ["UI", "SENTENCES", "WORDS", "STARTS"]) {
    const [own, all] = [new Set(l[table].map(([en]) => en)), new Set(reference[table].map(([en]) => en))];
    for (const en of all) if (!own.has(en) && !asked.has(en)) problems.push(`missing from ${table}: ${en}`);
    for (const en of own) if (!all.has(en)) problems.push(`not in ${table} of the others: ${en}`);
  }
  // As many forms of a word as the language's numbers ask for: one, a few and many in Russian.
  const rules = new Intl.PluralRules(l.name).resolvedOptions().pluralCategories;
  const forms = rules.includes("few") ? 3 : rules.includes("one") ? 2 : 1;
  for (const [en, text] of [...l.UI, ...l.SENTENCES, ...l.WORDS]) {
    if (!text) {
      problems.push(`no translation: ${en}`);
      continue;
    }
    const [asks, gives] = [names(en), names(text)];
    for (const n of gives) if (!asks.has(n)) problems.push(`a part English doesn't have, {${n}}: ${text}`);
    if (!DROPPED.has(en)) for (const n of asks) if (!gives.has(n)) problems.push(`the part {${n}} is gone: ${en} -> ${text}`);
    for (const p of parts(text)) if (p.forms && p.forms !== forms) problems.push(`${p.forms} forms for {${p.name}}, not ${forms}: ${text}`);
  }
  const start = new Map(l.STARTS);
  for (const [en, text] of l.SENTENCES) for (const [begins, own] of start) if (en.startsWith(begins) && !text.startsWith(own)) problems.push(`doesn't start with "${own}": ${text}`);
}

let failed = false;
for (const [name, problems] of wrong) {
  if (!problems.length) continue;
  failed = true;
  console.log(`${LOCALES}/${name} (${problems.length}):`);
  for (const p of problems) console.log("  " + p);
}
if (loose && suspects.length) {
  console.log(`\nTexts outside t() (${suspects.length}):`);
  for (const s of suspects) console.log("  " + s);
}
if (!failed) console.log(`All ${asked.size} texts of the screens and ${reference.SENTENCES.length} of the engine are there in ${[...wrong.keys()].join(", ")}.`);
process.exit(failed ? 1 : 0);

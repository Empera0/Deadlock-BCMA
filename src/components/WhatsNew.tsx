import { ReactNode, useEffect, useState } from "react";
import { getVersion } from "@tauri-apps/api/app";
import { LANG, t } from "../i18n";
import { marked } from "./marked";

/** The changelog in the other languages. One may lack a version: those before the language came, for example. */
const TRANSLATED = import.meta.glob<string>("../locales/*/news.md", { query: "?raw", import: "default" });

const SEEN_KEY = "seen-version";

/** Version numbers compared part by part. */
function newer(a: string, b: string): boolean {
  const x = a.split(".").map(Number);
  const y = b.split(".").map(Number);
  for (let i = 0; i < Math.max(x.length, y.length); i++) {
    if ((x[i] ?? 0) !== (y[i] ?? 0)) return (x[i] ?? 0) > (y[i] ?? 0);
  }
  return false;
}

interface Notes {
  version: string;
  date: string;
  body: string;
}

/** The versions of a changelog, newest first. */
function versions(changelog: string): Notes[] {
  const heads = [...changelog.matchAll(/^## \[(\d+\.\d+\.\d+)\](?:\s*–\s*(\S+))?\s*$/gm)];
  return heads.map((m, i) => {
    const end = heads[i + 1]?.index ?? changelog.search(/^\[\d+\.\d+\.\d+\]:/m);
    return { version: m[1], date: m[2] ?? "", body: changelog.slice(m.index + m[0].length, end > 0 ? end : undefined).trim() };
  });
}

/** What the versions after `seen`, up to `current`, bring: in the app's language, or in English for a version that
 *  has no notes in it. */
async function news(seen: string, current: string): Promise<Notes[]> {
  const [all, own] = await Promise.all([
    import("../../CHANGELOG.md?raw").then((m) => versions(m.default)),
    TRANSLATED[`../locales/${LANG}/news.md`]?.().then(versions),
  ]);
  return all.filter((v) => newer(v.version, seen) && !newer(v.version, current)).map((v) => own?.find((o) => o.version === v.version) ?? v);
}

/** The small subset of Markdown the changelog uses: headings, numbered items, nested bullets, paragraphs. */
function render(body: string): ReactNode {
  const out: ReactNode[] = [];
  let item: { text: string; sub: string[]; more: string[] } | null = null;
  const flush = () => {
    if (!item) return;
    const it = item;
    out.push(
      <div key={out.length} className="news-item">
        <p>{marked(it.text)}</p>
        {it.sub.length > 0 && (
          <ul>
            {it.sub.map((s, i) => (
              <li key={i}>{marked(s)}</li>
            ))}
          </ul>
        )}
        {it.more.map((m, i) => (
          <p key={i}>{marked(m)}</p>
        ))}
      </div>,
    );
    item = null;
  };
  for (const raw of body.split("\n")) {
    const line = raw.trimEnd();
    if (!line.trim()) continue;
    if (line.startsWith("### ")) {
      flush();
      out.push(<h4 key={out.length}>{line.slice(4)}</h4>);
    } else if (/^\d+\.\s/.test(line)) {
      flush();
      item = { text: line.replace(/^\d+\.\s/, ""), sub: [], more: [] };
    } else if (/^\s+-\s/.test(line) && item) {
      item.sub.push(line.replace(/^\s+-\s/, ""));
    } else if (item && /^\s+/.test(raw)) {
      item.more.push(line.trim());
    } else {
      flush();
      out.push(<p key={out.length}>{marked(line)}</p>);
    }
  }
  flush();
  return out;
}

/** After the app updates itself, what the new version brings, once. */
export default function WhatsNew() {
  const [notes, setNotes] = useState<Notes[]>([]);
  useEffect(() => {
    getVersion()
      .then(async (current) => {
        let seen: string | null = null;
        try {
          seen = localStorage.getItem(SEEN_KEY);
          localStorage.setItem(SEEN_KEY, current);
        } catch {
          return;
        }
        // A fresh install has nothing to compare with.
        if (seen && newer(current, seen)) setNotes(await news(seen, current));
      })
      .catch(() => {});
  }, []);
  if (notes.length === 0) return null;
  return (
    <div className="overlay" onClick={() => setNotes([])}>
      <div className="whats-new" role="dialog" aria-label={t("What's new")} onClick={(e) => e.stopPropagation()}>
        <div className="whats-new-head">
          <b>{t("Updated to {v}", { v: notes[0].version })}</b>
          <button className="ghost small" onClick={() => setNotes([])}>
            {t("Close")}
          </button>
        </div>
        <div className="whats-new-body">
          {notes.map((n) => (
            <section key={n.version}>
              <h3>
                {n.version} <small className="muted">{n.date}</small>
              </h3>
              {render(n.body)}
            </section>
          ))}
        </div>
      </div>
    </div>
  );
}

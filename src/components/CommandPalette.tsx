import { useMemo, useRef, useState } from "react";
import { englishName, searched } from "../engineText";
import { t } from "../i18n";
import Overlay from "./Overlay";

export interface Command {
  key: string;
  label: string;
  /** What kind of thing it is, or where it is, shown on the right. */
  hint: string;
  icon?: string;
  /** What else it is looked for by, besides its name and its hint. */
  also?: string[];
  run: () => void;
}

/** The keys that open it. */
export const SEARCH_KEYS = navigator.platform.startsWith("Mac") ? "⌘ K" : "Ctrl K";

/** Listed at most: every hero, item and ability is more than anyone reads. */
const MOST = 40;
/** How long a part that was looked for may take to appear, and how long it stays marked. */
const APPEARS_MS = 3_000;
const MARKED_MS = 1_800;

/** Brings a part of the page into view and marks it for a moment, as soon as it is there. */
export function showPart(id: string) {
  const until = Date.now() + APPEARS_MS;
  const look = () => {
    const part = document.getElementById(id);
    if (!part) return void (Date.now() < until && requestAnimationFrame(look));
    // One that is as tall as the window is read from its top.
    part.scrollIntoView({ block: part.offsetHeight > innerHeight * 0.7 ? "start" : "center" });
    part.animate([{ outline: "2px solid var(--accent)" }, { outline: "2px solid var(--accent)", offset: 0.6 }, { outline: "2px solid transparent" }], MARKED_MS);
  };
  requestAnimationFrame(look);
}

/** How well something fits what is typed, 0 the best: its name is that, starts with it, has a word that does, or has it
 *  inside; or every word typed is somewhere among all it is found by. Nothing when it doesn't fit. */
function fit(names: string[], all: string, typed: string): number | null {
  const place = (n: string) => (n === typed ? 0 : n.startsWith(typed) ? 1 : n.includes(" " + typed) ? 2 : n.includes(typed) ? 3 : 4);
  const best = Math.min(...names.map(place));
  return best < 4 || typed.split(" ").every((word) => all.includes(word)) ? best : null;
}

/** Ctrl+K: anything in the app by a few letters of its name: a hero, an item, an ability, a screen or an action. */
export default function CommandPalette({ onClose, commands }: { onClose: () => void; commands: Command[] }) {
  const [query, setQuery] = useState("");
  const [at, setAt] = useState(0);
  const list = useRef<HTMLDivElement>(null);
  // Names are found in the app's language and in English.
  const index = useMemo(() => {
    const forms = (texts: string[]) => texts.flatMap((s) => [s, englishName(s)]).map(searched);
    return commands.map((c) => ({ c, names: forms([c.label]), all: forms([c.label, c.hint, ...(c.also ?? [])]).join(" ") }));
  }, [commands]);
  const shown = useMemo(() => {
    const typed = searched(query.trim());
    // Until something is typed: what has no picture to know it by, which is the screens and their parts.
    if (!typed) return commands.filter((c) => !c.icon);
    return index
      .flatMap(({ c, names, all }) => {
        const place = fit(names, all, typed);
        return place === null ? [] : [{ c, place }];
      })
      .sort((a, b) => a.place - b.place)
      .slice(0, MOST)
      .map(({ c }) => c);
  }, [query, index]);
  const pick = (c: Command | undefined) => {
    if (!c) return;
    onClose();
    c.run();
  };
  const go = (to: number) => {
    const next = Math.max(0, Math.min(to, shown.length - 1));
    setAt(next);
    list.current?.children[next]?.scrollIntoView({ block: "nearest" });
  };
  return (
    <Overlay className="palette-overlay" onClose={onClose}>
      <div className="palette" role="dialog" aria-label={t("Search")}>
        <input
          autoFocus
          value={query}
          placeholder={t("Type a hero, an item, an ability or a screen…")}
          onChange={(e) => {
            setQuery(e.target.value);
            setAt(0);
            list.current?.scrollTo(0, 0);
          }}
          onKeyDown={(e) => {
            if (e.key === "ArrowDown") (e.preventDefault(), go(at + 1));
            if (e.key === "ArrowUp") (e.preventDefault(), go(at - 1));
            if (e.key === "Enter") pick(shown[at]);
          }}
        />
        <div className="palette-list" ref={list}>
          {shown.map((c, i) => (
            // The list moving under a still mouse doesn't choose what comes under it.
            <button key={c.key} className={"palette-item" + (i === at ? " on" : "")} onMouseMove={() => i !== at && setAt(i)} onClick={() => pick(c)}>
              {c.icon ? <img src={c.icon} alt="" loading="lazy" /> : <span className="palette-dot" />}
              <span>{c.label}</span>
              <small>{c.hint}</small>
            </button>
          ))}
          {shown.length === 0 && <p className="muted">{t("Nothing found.")}</p>}
        </div>
      </div>
    </Overlay>
  );
}

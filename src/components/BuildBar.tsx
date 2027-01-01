import { useState } from "react";
import { Build, fmt, Hero, Item, Sheet } from "../api";
import { buildLink, readLink } from "../share";
import { buildCard } from "../buildCard";
import BuildCompare from "./BuildCompare";
import { t } from "../i18n";

interface Props {
  build: Build;
  heroes: Hero[];
  sheet: Sheet | null;
  items: Map<string, Item>;
  onChange: (patch: Partial<Build>) => void;
}

/** Copies a link to the build, and opens a pasted one. */
function ShareButtons({ build, heroes, items, sheet, onChange }: Pick<Props, "build" | "heroes" | "items" | "sheet" | "onChange">) {
  const [importing, setImporting] = useState(false);
  const [comparing, setComparing] = useState(false);
  const [link, setLink] = useState("");
  const [note, setNote] = useState("");
  const share = () => {
    const text = buildLink(build, heroes, items);
    navigator.clipboard.writeText(text).then(
      () => setNote(t("Link copied. Send it to anyone")),
      () => {
        // Without clipboard access the link is shown to copy by hand.
        setLink(text);
        setImporting(true);
        setNote(t("Copy the link from the field"));
      },
    );
  };
  // The build as a picture: copied to paste in a chat, or saved when copying is not allowed.
  const picture = async () => {
    const hero = heroes.find((h) => h.class_name === build.hero);
    if (!hero) return;
    setNote(t("Drawing…"));
    try {
      const blob = await buildCard(build, hero, heroes, items, sheet);
      try {
        await navigator.clipboard.write([new ClipboardItem({ "image/png": blob })]);
        setNote(t("Build picture copied. Paste it into any chat"));
      } catch {
        const a = document.createElement("a");
        a.href = URL.createObjectURL(blob);
        a.download = `${hero.name} build.png`;
        a.click();
        setNote(t("Build picture saved"));
      }
    } catch (e) {
      setNote(e instanceof Error ? e.message : String(e));
    }
  };
  const load = () => {
    try {
      onChange(readLink(link, heroes, [...items.values()]));
      setImporting(false);
      setLink("");
      setNote(t("Opened the build from the link"));
    } catch (e) {
      setNote(e instanceof Error ? e.message : String(e));
    }
  };
  return (
    <span className="share">
      <button className="ghost" onClick={share} title={t("Copy a link to this build. It opens in any browser, with nothing to install.")}>
        {t("Share")}
      </button>
      <button className="ghost" onClick={picture} disabled={build.purchases.length === 0} title={t("Copy the build as a picture: the hero, its items in order, its numbers and its link")}>
        {t("Picture")}
      </button>
      <button className="ghost" onClick={() => setComparing(true)} title={t("Put this build next to a saved one: power as souls grow and the finished numbers")}>
        {t("Compare")}
      </button>
      {comparing && <BuildCompare current={build} heroes={heroes} items={items} onClose={() => setComparing(false)} />}
      <button className="ghost" onClick={() => setImporting(!importing)} title={t("Open a build from a link")}>
        {t("Import")}
      </button>
      {importing && (
        <>
          <input
            className="share-code"
            placeholder={t("Paste a build link")}
            value={link}
            onChange={(e) => setLink(e.target.value)}
            onKeyDown={(e) => e.key === "Enter" && load()}
            onFocus={(e) => e.target.select()}
            autoFocus
          />
          <button onClick={load} disabled={!link.trim()}>
            {t("Load")}
          </button>
        </>
      )}
      {note && <span className="muted">{note}</span>}
    </span>
  );
}

export default function BuildBar({ build, heroes, sheet, items, onChange }: Props) {
  const count = build.purchases.length;
  const upto = build.upto ?? count;
  const owned = new Set(sheet?.owned ?? []);
  const steps = new Map(sheet?.steps.map((s) => [s.item, s]) ?? []);

  const move = (index: number, dir: -1 | 1) => {
    const next = [...build.purchases];
    const j = index + dir;
    if (j < 0 || j >= next.length) return;
    [next[index], next[j]] = [next[j], next[index]];
    onChange({ purchases: next });
  };
  const remove = (className: string) =>
    onChange({
      purchases: build.purchases.filter((p) => p !== className),
      active: build.active.filter((a) => a !== className),
      upto: null,
    });
  const toggleActive = (className: string) =>
    onChange({
      active: build.active.includes(className)
        ? build.active.filter((a) => a !== className)
        : [...build.active, className],
    });

  return (
    <section className="buildbar">
      <div className="buildbar-head">
        <strong>{t("Purchase order")}</strong>
        {sheet && (
          <span className="muted">
            {t("{a}/{b} slots · {n} souls spent", { a: sheet.slots_used, b: sheet.slot_limit, n: fmt(sheet.spent) })}
          </span>
        )}
        {count > 0 && (
          <>
            <input
              type="range"
              min={0}
              max={count}
              value={upto}
              onChange={(e) => onChange({ upto: Number(e.target.value) === count ? null : Number(e.target.value) })}
            />
            <span className="muted">
              {t("{a}/{b} purchases counted", { a: upto, b: count })}
            </span>
            <button className="ghost" onClick={() => onChange({ purchases: [], active: [], upto: null })}>
              {t("Clear")}
            </button>
          </>
        )}
        <ShareButtons build={build} heroes={heroes} items={items} sheet={sheet} onChange={onChange} />
      </div>
      <div className="chips">
        {count === 0 && <span className="muted">{t("Click an item in the shop to add it to your build.")}</span>}
        {build.purchases.map((className, i) => {
          const item = items.get(className);
          if (!item) return null;
          const future = i >= upto;
          const consumed = !future && !owned.has(className);
          const conditional = item.props.some((p) => p.modifier && p.section !== "innate");
          const on = build.active.includes(className);
          const step = steps.get(className);
          return (
            <div
              key={className}
              className={`chip ${item.category}${future ? " future" : ""}${consumed ? " consumed" : ""}`}
            >
              <span className="chip-index">{i + 1}</span>
              <span className="chip-slot" title={item.name}>
                <img src={item.icon} alt="" />
              </span>
              <div className="chip-text">
                <span>{item.name}</span>
                <small>{consumed ? t("upgraded") : t("{n} souls", { n: fmt(step ? step.paid : item.cost) })}</small>
              </div>
              {item.imbue && !consumed && (
                <select
                  className="imbue"
                  title={t("Ability this item is imbued into")}
                  value={build.imbues[className] ?? ""}
                  onChange={(e) => {
                    const imbues = { ...build.imbues };
                    if (e.target.value === "") delete imbues[className];
                    else imbues[className] = Number(e.target.value);
                    onChange({ imbues });
                  }}
                >
                  <option value="">{t("Imbue…")}</option>
                  {sheet?.abilities.map((a, index) =>
                    item.imbue === "imbue_active_non_ult" && index === 3 ? null : (
                      <option key={a.class_name} value={index}>
                        {a.name}
                      </option>
                    ),
                  )}
                </select>
              )}
              {conditional && !item.imbue && (
                <button
                  className={"chip-btn cond" + (on ? " on" : "")}
                  title={t("Include conditional (passive/active) effects")}
                  onClick={() => toggleActive(className)}
                >
                  ⚡
                </button>
              )}
              <button className="chip-btn" title={t("Move earlier")} onClick={() => move(i, -1)}>
                ‹
              </button>
              <button className="chip-btn" title={t("Move later")} onClick={() => move(i, 1)}>
                ›
              </button>
              <button className="chip-btn" title={t("Remove")} onClick={() => remove(className)}>
                ×
              </button>
            </div>
          );
        })}
      </div>
      {sheet?.errors.map((e) => (
        <div key={e} className="error">
          {e}
        </div>
      ))}
    </section>
  );
}

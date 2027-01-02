import { ReactNode, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { WEB } from "#platform";
import { api, Build, Combo, ComboResult, EMPTY_MAP, EMPTY_ZONE, fmt, GameData, Hero, Ranked, Sheet, MatchPreset } from "./api";
import { costName } from "./components/BrawlGuide";
import BuildBar from "./components/BuildBar";
import BuildFinder from "./components/BuildFinder";
import ComparePanel from "./components/ComparePanel";
import DraftView from "./components/DraftView";
import ComboPanel from "./components/ComboPanel";
import GeneratorView, { GENERATOR_TABS, GeneratorTab } from "./components/GeneratorView";
import MiscPanel from "./components/MiscPanel";
import HeroPicker from "./components/HeroPicker";
import MatchView from "./components/MatchView";
import MyGame from "./components/MyGame";
import Shop from "./components/Shop";
import StatsPanel from "./components/StatsPanel";
import Guide, { GuideButton, useFirstStart, useGuide } from "./components/Guide";
import SettingsView, { SETTINGS_PARTS } from "./components/SettingsView";
import ItemsView, { AskedItems } from "./components/ItemsView";
import TiersView from "./components/TiersView";
import CommandPalette, { Command, SEARCH_KEYS, showPart } from "./components/CommandPalette";
import PostMatch from "./components/PostMatch";
import LaneNote from "./components/LaneNote";
import LiveView from "./components/LiveView";
import WindowsApp, { GetApp, onWindows } from "./components/WindowsApp";
import { TOPICS } from "./itemNumbers";
import { useLive } from "./liveMatch";
import { SETTINGS, useSetting } from "./settings";
import PatchNotes from "./components/PatchNotes";
import ShareMatches from "./components/ShareMatches";
import UpdateBanner from "./components/UpdateBanner";
import WhatsNew from "./components/WhatsNew";
import { usePhone, useShown } from "./phone";
import { dropLink, LINK, MATCH_LINK, readLink, readMatch, MatchRef } from "./share";
import { COMMA, date, t } from "./i18n";

const STORAGE_KEY = "current-build";
const COMBO_KEY = "current-combo";

function restoreCombo(): Combo {
  const empty: Combo = { actions: [], headshot_rate: 0, own_health: 50, enemy: null, zone: EMPTY_ZONE };
  try {
    const raw = localStorage.getItem(COMBO_KEY);
    if (!raw) return empty;
    const saved = JSON.parse(raw);
    return { ...empty, ...saved, zone: { ...EMPTY_ZONE, ...saved.zone } };
  } catch {
    return empty;
  }
}

const emptyBuild = (hero: string): Build => ({
  hero,
  purchases: [],
  upto: null,
  souls: null,
  active: [],
  ability_tiers: [0, 0, 0, 0],
  imbues: {},
  map: EMPTY_MAP,
  copied_ult: null,
  target: { health: 2000, bullet_resist: 0, spirit_resist: 0 },
});

function restoreBuild(): Build | null {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) return null;
    const saved = JSON.parse(raw);
    return { ...emptyBuild(""), ...saved, map: { ...EMPTY_MAP, ...saved.map, statues: { ...EMPTY_MAP.statues, ...saved.map?.statues } } };
  } catch {
    return null;
  }
}

/** A screen that stays as it was left while another one is looked at. It starts when it is first opened. */
function Kept({ shown, children }: { shown: boolean; children: ReactNode }) {
  const [opened, setOpened] = useState(shown);
  if (shown && !opened) setOpened(true);
  return opened && <div style={{ display: shown ? "contents" : "none" }}>{children}</div>;
}

type Mode = "build" | "generator" | "draft" | "live" | "heroes" | "items" | "mygame" | "match" | "settings";
/** The screens, in the order of the top menu; the names translated where shown. */
const SCREENS: [Mode, string][] = [
  ["build", "Build maker"],
  ["generator", "Build generator"],
  ["draft", "Draft"],
  ["live", "Live"],
  ["heroes", "Hero tiers"],
  ["items", "Items"],
  ["mygame", "My game"],
  ["match", "Match analysis"],
  ["settings", "Settings"],
];

type Tab = "stats" | "combo" | "misc" | "compare";
/** The parts beside the shop, in order; the names translated where shown. */
const SIDE_TABS: [Tab, string][] = [
  ["stats", "Stats"],
  ["combo", "Combo"],
  ["misc", "Misc"],
  ["compare", "Compare"],
];

export default function App() {
  const [data, setData] = useState<GameData | null>(null);
  const [build, setBuild] = useState<Build | null>(null);
  const [sheet, setSheet] = useState<Sheet | null>(null);
  const [ranked, setRanked] = useState<Ranked[]>([]);
  const [metric, setMetric] = useState("dps_sustained");
  const [conditional, setConditional] = useState(false);
  const [picking, setPicking] = useState(false);
  const [finding, setFinding] = useState(false);
  const [saved, setSaved] = useState<string[]>([]);
  const [name, setName] = useState("");
  const [status, setStatus] = useState("");
  const [tab, setTab] = useState<Tab>("stats");
  // A phone has no room for the shop beside the rest: it is the first of the tabs there. A link is opened to be looked at.
  const phone = usePhone();
  const [shopping, setShopping] = useState(() => !location.hash.startsWith(LINK));
  // The match of the link the page was opened with.
  const [asked] = useState(() => (location.hash.startsWith(MATCH_LINK) ? readMatch(location.hash) : null));
  const [mode, setMode] = useState<Mode>(asked ? "match" : "build");
  const menu = useShown<HTMLElement>(mode);
  // On a phone the page itself scrolls: each screen starts at its top.
  useEffect(() => {
    if (phone) window.scrollTo(0, 0);
  }, [mode, phone]);
  const guide = useGuide();
  useFirstStart(() => guide.show("start"));
  // The build of the link the page was opened with. The player's own build is kept until this one is changed.
  const opened = useRef<Build | null>(null);
  const openLink = (d: GameData) => {
    if (!location.hash.startsWith(LINK)) return null;
    try {
      opened.current = { ...emptyBuild(""), ...readLink(location.hash, d.heroes, d.items) };
      setStatus(t("Opened the build from the link"));
      return opened.current;
    } catch (e) {
      setStatus(e instanceof Error ? e.message : String(e));
      return null;
    }
  };
  /** A match player handed to the master builder. */
  const [masterPreset, setMasterPreset] = useState<MatchPreset | null>(null);
  const [generatorTab, setGeneratorTab] = useState<GeneratorTab>("calculated");
  const openGenerator = (tab: GeneratorTab) => {
    setGeneratorTab(tab);
    setMode("generator");
  };
  const plan = (preset: MatchPreset) => {
    setMasterPreset(preset);
    openGenerator("master");
  };
  // The hero the Items screen is about; null for all of them. And what it was last asked to open on.
  const [itemHero, setItemHero] = useState<number | null>(null);
  const [askedItems, setAskedItems] = useState<AskedItems | null>(null);
  const [searching, setSearching] = useState(false);
  // The match being played: the Live tab is marked while one is on, and opens when one starts.
  const live = useLive();
  const [liveSwitch] = useSetting(SETTINGS.liveSwitch);
  useEffect(() => {
    if ((live.phase === "loading" || live.phase === "ready") && live.matchId !== null && liveSwitch !== "0") setMode("live");
  }, [live.matchId]);
  // A match to open in Match analysis, from a link or from another screen.
  const [openMatch, setOpenMatch] = useState<(MatchRef & { key: number }) | null>(asked && { ...asked, key: 0 });
  useEffect(() => {
    if (mode !== "match" && location.hash.startsWith(MATCH_LINK)) dropLink();
  }, [mode]);
  // Ctrl+K (or Cmd+K) opens the search from anywhere.
  useEffect(() => {
    const on = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setSearching((v) => !v);
      }
    };
    window.addEventListener("keydown", on);
    return () => window.removeEventListener("keydown", on);
  }, []);
  const [combo, setCombo] = useState<Combo>(restoreCombo);
  const [comboResult, setComboResult] = useState<ComboResult | null>(null);

  useEffect(() => {
    api
      .getData()
      .then((d) => {
        setData(d);
        const restored = restoreBuild();
        const valid = restored && d.heroes.some((h) => h.class_name === restored.hero);
        setBuild(openLink(d) ?? (valid ? restored : emptyBuild(d.heroes[0].class_name)));
        // A newer version of the game is looked for on every start, so a new hero or a patch shows up without a click.
        api
          .refreshData(false)
          .then((fresh) => {
            setData(fresh);
            const known = new Set(d.heroes.map((h) => h.class_name));
            const added = fresh.heroes.filter((h) => !known.has(h.class_name)).map((h) => h.name);
            if (added.length) setStatus(t("Game data updated. New hero: {names}", { names: added.join(COMMA) }));
            else if (fresh.client_version !== d.client_version) setStatus(t("Game data updated to version {v}", { v: fresh.client_version ?? "?" }));
          })
          .catch(() => {});
      })
      .catch((e) => setStatus(String(e)));
    api.listBuilds().then(setSaved).catch(() => {});
  }, []);

  // Another link opened in the same page.
  useEffect(() => {
    if (!data) return;
    const on = () => {
      const match = location.hash.startsWith(MATCH_LINK) && readMatch(location.hash);
      if (match) {
        setOpenMatch({ ...match, key: Date.now() });
        setMode("match");
        return;
      }
      const build = openLink(data);
      if (!build) return;
      setBuild(build);
      setMode("build");
    };
    window.addEventListener("hashchange", on);
    return () => window.removeEventListener("hashchange", on);
  }, [data]);

  useEffect(() => {
    if (!build) return;
    if (build !== opened.current) {
      if (location.hash.startsWith(LINK)) dropLink();
      try {
        localStorage.setItem(STORAGE_KEY, JSON.stringify(build));
      } catch {
        // without persistent storage the build only lives for this session
      }
    }
    let stale = false;
    api
      .compute(build)
      .then((s) => !stale && setSheet(s))
      .catch((e) => !stale && setStatus(String(e)));
    api
      .rankNext(build, metric, conditional)
      .then((r) => !stale && setRanked(r))
      .catch(() => !stale && setRanked([]));
    return () => {
      stale = true;
    };
  }, [build, metric, conditional, data]);

  useEffect(() => {
    if (!build) return;
    try {
      localStorage.setItem(COMBO_KEY, JSON.stringify(combo));
    } catch {
      // without persistent storage the combo only lives for this session
    }
    let stale = false;
    api
      .simulateCombo(build, combo)
      .then((r) => !stale && setComboResult(r))
      .catch((e) => !stale && setStatus(String(e)));
    return () => {
      stale = true;
    };
  }, [build, combo, data]);

  const patch = useCallback((p: Partial<Build>) => setBuild((b) => (b ? { ...b, ...p } : b)), []);
  const items = useMemo(() => new Map(data?.items.map((i) => [i.class_name, i]) ?? []), [data]);
  const owned = useMemo(() => new Set(sheet?.owned ?? []), [sheet]);
  const purchased = useMemo(() => new Set(build?.purchases ?? []), [build]);

  if (!data || !build)
    return (
      <div className="loading">
        {WEB && <img src="./icon-192.png" alt="" />}
        {status || t("Loading…")}
      </div>
    );
  const hero = data.heroes.find((h) => h.class_name === build.hero) ?? data.heroes[0];

  const toggleItem = (className: string) => {
    if (build.purchases.includes(className)) {
      patch({
        purchases: build.purchases.filter((p) => p !== className),
        active: build.active.filter((a) => a !== className),
        upto: null,
      });
    } else {
      patch({ purchases: [...build.purchases, className], upto: null });
    }
  };

  const run = async (label: string, action: () => Promise<void>) => {
    try {
      await action();
      setStatus(label);
    } catch (e) {
      setStatus(String(e));
    }
  };
  const save = () =>
    run(t("Saved \"{name}\"", { name }), async () => {
      await api.saveBuild(name, build);
      setSaved(await api.listBuilds());
    });
  const load = (n: string) =>
    run(t("Loaded \"{name}\"", { name: n }), async () => {
      setBuild({ ...emptyBuild(hero.class_name), ...(await api.loadBuild(n)) });
      setName(n);
    });
  const remove = () =>
    run(t("Deleted \"{name}\"", { name }), async () => {
      await api.deleteBuild(name);
      setSaved(await api.listBuilds());
    });
  const refresh = () => {
    setStatus(t("Downloading data…"));
    run(t("Data updated"), async () => setData(await api.refreshData(true)));
  };

  const openHero = (h: Hero) => {
    if (h.class_name !== build.hero) patch({ hero: h.class_name, ability_tiers: [0, 0, 0, 0] });
    setMode("build");
  };
  const openTab = (key: Tab) => {
    setMode("build");
    setTab(key);
    setShopping(false);
  };
  const openItems = (what: AskedItems) => {
    setAskedItems(what);
    setMode("items");
  };
  /** What the search at the top finds, those a name fits equally well in this order. */
  const everything = (): Command[] => {
    const nameOf = new Map(SCREENS);
    const part = (screen: Mode, label: string, run: () => void, inside: string[] = []): Command => ({
      key: `${screen}: ${label}`,
      label: t(label),
      hint: t(nameOf.get(screen)!),
      also: [label, ...inside].flatMap((x) => [x, t(x)]),
      run,
    });
    return [
      ...data.heroes.map((h) => ({ key: h.class_name, label: h.name, hint: t("Hero"), icon: h.icon, run: () => openHero(h) })),
      ...data.items.map((i) => ({
        key: i.class_name,
        label: i.name,
        hint: `${t("Item")} · ${costName(i.cost)}`,
        icon: i.icon,
        run: () => {
          setItemHero(null);
          openItems({ item: i.class_name });
        },
      })),
      ...data.heroes.flatMap((h) =>
        (h.abilities ?? []).map((a) => ({
          key: `${h.class_name}: ${a.class_name}`,
          label: a.name,
          hint: `${t("Ability")} · ${h.name}`,
          icon: a.icon,
          run: () => {
            openHero(h);
            openTab("stats");
            showPart("ability-" + a.class_name);
          },
        })),
      ),
      ...SCREENS.map(([key, label]) => ({ key, label: t(label), hint: t("Screen"), also: [label], run: () => setMode(key) })),
      { key: "refresh", label: t("Update data"), hint: t("Action"), run: refresh },
      { key: "guide", label: t("Open the guide"), hint: t("Action"), run: () => guide.show(mode) },
      ...saved.map((n) => ({
        key: "saved: " + n,
        label: n,
        hint: t("Your builds"),
        run: () => {
          setMode("build");
          load(n);
        },
      })),
      part("build", "Deadlock builds", () => {
        setMode("build");
        setFinding(true);
      }),
      ...SIDE_TABS.map(([key, label]) => part("build", label, () => openTab(key))),
      ...GENERATOR_TABS.map(([key, label]) => part("generator", label, () => openGenerator(key))),
      ...TOPICS.map(([topic, label]) => part("items", label, () => openItems({ topic }))),
      ...SETTINGS_PARTS.map(([id, label, inside]) =>
        part(
          "settings",
          label,
          () => {
            setMode("settings");
            showPart(id);
          },
          inside,
        ),
      ),
    ];
  };

  const maxSouls = hero.levels[hero.levels.length - 1]?.required_souls ?? 50000;
  const souls = Math.max(build.souls ?? 0, sheet?.spent ?? 0);

  return (
    <div className="app">
      <header className="topbar">
        <span className="brand">
          {/* The app icon's padlock, drawn in the text color. */}
          <svg className="brand-mark" viewBox="8 6 16 20" aria-hidden="true">
            <path fillRule="evenodd" d="M11 6h10v8h-2V8h-6v6h-2zM8 14h16v12H8zM12 19v5h2v-5zM15 17v7h2v-7zM18 21v3h2v-3z" />
          </svg>
          <span className="brand-name">
            DEADLOCK <i>BCMA</i>
          </span>
        </span>
        <nav className="tabs" ref={menu}>
          {SCREENS.map(([key, label]) => (
            <button key={key} className={mode === key ? "on" : ""} onClick={() => setMode(key)}>
              {t(label)}
              {key === "live" && (live.phase === "loading" || live.phase === "ready") && <span className="live-tab-dot" />}
            </button>
          ))}
        </nav>
        <button className="search" onClick={() => setSearching(true)} title={t("Search heroes, items, abilities and screens")}>
          <svg viewBox="0 0 24 24" width="14" height="14">
            <path d="M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14zM20 20l-4-4" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" />
          </svg>
          <span>{t("Search…")}</span>
          <kbd>{SEARCH_KEYS}</kbd>
        </button>
        <div className="top-actions">
          <UpdateBanner />
          <WhatsNew />
          <PatchNotes dataAt={data.fetched_at} />
          {!WEB && <ShareMatches quiet />}
          <button
            className="ghost icon"
            onClick={refresh}
            title={t("Update data") + " · " + t("Game") + ` ${data.client_version ?? "?"} · ${date(data.fetched_at)}`}
          >
            <svg viewBox="0 0 24 24" width="15" height="15">
              <path d="M20 11a8 8 0 1 0-2.3 5.7M20 4v7h-7" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" />
            </svg>
          </button>
          <GuideButton onOpen={() => guide.show(mode)} />
        </div>
        {WEB && onWindows() && <GetApp label={t("Download")} />}
      </header>
      {searching && <CommandPalette commands={everything()} onClose={() => setSearching(false)} />}
      <div className="page">
      <header className={mode}>
        <button className="hero-button" onClick={() => setPicking(true)}>
          <img src={hero.icon} alt="" />
          <span>
            <strong>{hero.name}</strong>
            <small>{t("Change hero")}</small>
          </span>
        </button>
        <label className="souls">
          {t("Total souls")}
          <input
            type="range"
            min={0}
            max={maxSouls}
            step={100}
            value={souls}
            onChange={(e) => patch({ souls: Number(e.target.value) })}
          />
          <input
            type="number"
            min={0}
            step={100}
            value={souls}
            onChange={(e) => patch({ souls: Math.max(0, Math.round(Number(e.target.value) || 0)) })}
          />
          {sheet && (
            <>
              <b>{t("Level")}</b>
              <input
                type="number"
                className="level-input"
                title={t("Sets total souls to the amount needed for this level")}
                min={1}
                max={hero.levels.length}
                value={sheet.level}
                onChange={(e) => {
                  const level = Math.min(hero.levels.length, Math.max(1, Math.round(Number(e.target.value) || 1)));
                  patch({ souls: hero.levels[level - 1]?.required_souls ?? 0 });
                }}
              />
            </>
          )}
        </label>
        {mode === "build" && (
          <button className="find-builds" onClick={() => setFinding(true)} title={t("Open a build from a link, or one made in the game")}>
            <strong>{t("Deadlock builds")}</strong>
            <small>{t("Find by name or number")}</small>
          </button>
        )}
        <div className="data-info">{status && <small className="status">{status}</small>}</div>
      </header>
      {!WEB && (
        <>
          <LaneNote heroes={data.heroes} hidden={mode === "live"} />
          <PostMatch
            onOpen={(id) => {
              setOpenMatch({ id, key: Date.now() });
              setMode("match");
            }}
          />
        </>
      )}
      <Guide open={guide.open} topic={guide.topic} onClose={guide.close} onTopic={guide.setTopic} />

      <Kept shown={mode === "match"}>
        <MatchView
          heroes={data.heroes}
          open={openMatch}
          onOpenBuild={(b, target) => {
            // The builder keeps its own target unless the build is opened against an enemy of the match.
            setBuild({ ...emptyBuild(b.hero), ...b, target: target ?? build.target });
            setMode("build");
            setStatus(target ? t("Opened a build from the match, with that enemy as the target") : t("Opened a build from the match"));
          }}
          onOpenMaster={plan}
        />
      </Kept>

      <Kept shown={mode === "mygame"}>
        <MyGame
          shown={mode === "mygame"}
          catalog={items}
          onOpenMatch={(id) => {
            setOpenMatch({ id, key: Date.now() });
            setMode("match");
          }}
        />
      </Kept>

      {mode === "settings" && (
        <SettingsView version={data.client_version ?? null} fetchedAt={data.fetched_at} onRefresh={refresh} onGuide={() => guide.show("setup")} />
      )}

      <Kept shown={mode === "draft"}>
        <DraftView heroes={data.heroes} onPlan={plan} />
      </Kept>

      {mode === "live" &&
        (WEB ? (
          <div className="live-view">
            <WindowsApp />
          </div>
        ) : (
          <LiveView heroes={data.heroes} onPlan={plan} />
        ))}

      {mode === "heroes" && (
        <TiersView
          heroes={data.heroes}
          onBuild={(heroClass) => {
            if (heroClass !== build.hero) setBuild({ ...emptyBuild(heroClass), target: build.target, map: build.map });
            openGenerator("popular");
          }}
          onItems={(heroId) => {
            setItemHero(heroId);
            setMode("items");
          }}
        />
      )}

      <Kept shown={mode === "items"}>
        <ItemsView shown={mode === "items"} heroes={data.heroes} catalog={items} asked={askedItems} hero={itemHero} onHero={setItemHero} />
      </Kept>

      {mode === "generator" && sheet && (
        <GeneratorView
          heroes={data.heroes}
          hero={hero}
          build={build}
          souls={sheet.souls}
          preset={masterPreset}
          tab={generatorTab}
          onTab={setGeneratorTab}
          onUse={(purchases, what, imbues, heroClass) => {
            // A build for another hero (the master builder's) switches the builder to that hero.
            if (heroClass && heroClass !== build.hero) {
              setBuild({ ...emptyBuild(heroClass), target: build.target, purchases, active: purchases, imbues: imbues ?? {} });
            } else {
              patch({ purchases, active: purchases, upto: null, imbues: imbues ?? {} });
            }
            setMode("build");
            setStatus(what);
          }}
          onFight={(f) => {
            setBuild({ ...emptyBuild(f.hero), target: build.target, map: build.map, purchases: f.purchases, active: f.purchases, imbues: f.imbues, souls: f.souls, ability_tiers: f.tiers });
            setCombo((c) => ({ ...c, enemy: f.enemy }));
            setMode("build");
            setTab("combo");
            setShopping(false);
            setStatus(f.what);
          }}
        />
      )}

      <main
        className={"arena" + (!phone ? "" : shopping ? " shopping" : " looking")}
        style={{ display: mode === "build" ? undefined : "none", ...(hero.background ? { ["--hero-bg" as string]: `url("${hero.background}")` } : {}) }}
      >
        <Shop items={data.items} owned={owned} purchased={purchased} onToggle={toggleItem} />
        {sheet && (
          <div className="side">
            <div className="side-tabs">
              {phone && (
                <button className={shopping ? "on" : ""} onClick={() => setShopping(true)}>
                  {t("Items")}
                </button>
              )}
              {SIDE_TABS.map(([key, label]) => (
                <button
                  key={key}
                  className={tab === key && !(phone && shopping) ? "on" : ""}
                  onClick={() => {
                    setTab(key);
                    setShopping(false);
                  }}
                >
                  {t(label)}
                </button>
              ))}
            </div>
            {tab === "stats" ? (
              <StatsPanel
                heroes={data.heroes}
                hero={hero}
                build={build}
                sheet={sheet}
                ranked={ranked}
                metric={metric}
                conditional={conditional}
                onMetric={setMetric}
                onConditional={setConditional}
                onChange={patch}
                onBuy={toggleItem}
              />
            ) : tab === "combo" ? (
              <ComboPanel
                heroes={data.heroes}
                items={data.items}
                build={build}
                sheet={sheet}
                combo={combo}
                result={comboResult}
                onChange={setCombo}
                map={build.map}
                onMap={(map) => patch({ map })}
                onTarget={(target) => {
                  patch({ target });
                  setCombo({ ...combo, enemy: null });
                }}
              />
            ) : tab === "compare" ? (
              <ComparePanel heroes={data.heroes} items={items} build={build} sheet={sheet} />
            ) : (
              <MiscPanel sheet={sheet} build={build} />
            )}
          </div>
        )}
      </main>

      {mode === "build" && (
        <BuildBar build={build} heroes={data.heroes} sheet={sheet} items={items} onChange={patch}>
          <span className="saves">
            <input placeholder={t("Build name")} value={name} onChange={(e) => setName(e.target.value)} />
            <button onClick={save} disabled={!name.trim()}>
              {t("Save")}
            </button>
            <select value="" onChange={(e) => e.target.value && load(e.target.value)}>
              <option value="">{t("Load…")}</option>
              {saved.map((s) => (
                <option key={s}>{s}</option>
              ))}
            </select>
            <button className="ghost" onClick={remove} disabled={!saved.includes(name)}>
              {t("Delete")}
            </button>
          </span>
        </BuildBar>
      )}

      {finding && (
        <BuildFinder
          hero={build.hero}
          heroes={data.heroes}
          items={items}
          onClose={() => setFinding(false)}
          onOpen={(opened, what) => {
            patch(opened);
            setStatus(what);
          }}
        />
      )}

      {picking && (
        <HeroPicker
          heroes={data.heroes}
          selected={build.hero}
          onClose={() => setPicking(false)}
          onPick={(h) => {
            patch({ hero: h, ability_tiers: [0, 0, 0, 0] });
            setPicking(false);
          }}
        />
      )}
      <footer style={mode === "build" ? undefined : { display: "none" }}>
        {t("Click a stat to see where it comes from.")}
        {sheet && ` · ${t("{n} souls", { n: fmt(sheet.souls) })}`}
      </footer>
      </div>
    </div>
  );
}

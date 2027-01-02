<p align="center">
  <img src="docs/images/icon.png" width="112" alt="Deadlock BCMA icon">
</p>

<h1 align="center">Deadlock BCMA</h1>

<p align="center">
  <b>Build Calculator and Match Analysis for Deadlock</b><br>
  Works out every number from the game's own data, and shows you what really decided your matches.
</p>

<p align="center">
  English · Deutsch · Español · Français · Português (Brasil) · Türkçe · Русский · 简体中文
</p>

<p align="center">
  <a href="https://empera0.github.io/Deadlock-BCMA/"><b>Open it in your browser</b></a>
  &nbsp;·&nbsp;
  <a href="https://github.com/Empera0/Deadlock-BCMA/releases/latest"><b>Download for Windows</b></a>
</p>

---

## In your browser

[empera0.github.io/Deadlock-BCMA](https://empera0.github.io/Deadlock-BCMA/) opens on a Mac, on Linux and on your phone, with nothing to install. Your builds and settings stay in your browser.

![On a phone](docs/images/phone.png)

**Share** turns a build or a match into a link. Whoever opens it sees the build with all its numbers, or the whole analysis of the match, right in their browser.

A web page can't see your game, though. The Windows app can: when your match starts it shows both teams and your lane and makes your build on its own, and when the match ends it tells you how it went.

## On Windows

1. Download `Deadlock.BCMA_x.y.z_x64-setup.exe` from the [latest release](https://github.com/Empera0/Deadlock-BCMA/releases/latest).
2. Run it. If Windows says it protected your PC, that's only because the installer isn't signed with a paid certificate. Click **More info → Run anyway**.
3. Pick your language. It starts on English, and you can change it later in Settings.
4. Leave the desktop shortcut ticked and finish. The app opens on its own.

The app updates itself. When there's a new version, an **Update** button shows up at the top right.

## Build calculator

![Builder](docs/images/builder.png)

- A shop laid out like the one in the game, with every item's stats and text.
- Stats for any hero at any souls and level: weapon, vitality, spirit, and what they do against a target's health and resists. Click a stat to see where it comes from.
- **Combo**: put abilities, shots, melee and items in order and see the damage, the time to kill and the healing. **Who it kills** tries it on every hero at minutes 10, 20 and 30, and tells you which extra item would kill more of them. **Who kills you** turns it around: which heroes take you down by then, and the item that saves you from most of them.
- **Deadlock builds**: find a build made in the game by its name or number, see what its players really buy and what to change, and open it here.
- **Misc**: how fast your build clears camps, and what the Unstable Rift gives the team that's behind.
- **Advisor**: which purchase, upgrade or swap helps you most in a fight right now.

![Who the combo kills](docs/images/who-it-kills.png)

## Build generator

![Suggested builds](docs/images/builds.png)

- **Calculated**: pick a playstyle (full kit, gun, spirit, melee or frontline) and the app builds it from scratch, the way a match goes: cheap items in the lane, bigger ones later, selling the cheapest once the slots are full. Each time it buys whatever helps that playstyle most for its souls, with your hero's own abilities counted in. A bonus that needs a condition, such as being close to your target or above some health, counts for as much of a fight as it holds in real matches.
- **Popular**: the core build top players use on a hero, from the last two weeks of Eternus lobbies, and the items they add when a match calls for them.
- **Master builder**: pick both teams, mark your lane opponents and choose your role. The app builds your hero phase by phase (lane, first rift, second rift, all boons). It looks at what top players of your hero buy at each point, what each item adds to your own numbers and what it answers on the enemy team, and skips what your team already brings. It also tells you why it left the other good items out.

![Master builder](docs/images/master-builder.png)

## Hero tiers and draft

- **Hero tiers**: how often every hero wins at the ranks you choose, and a page for each hero: who it beats, who beats it, what to buy against it, who it plays well with and a guide.
- **Draft**: add the heroes as they're picked and see who works against their team and who the other side will probably ban.
- **Street Brawl**: its own tiers, the order to put your points in round by round, and what to pick. Type the items you're offered and take the one on top.

![Street Brawl](docs/images/street-brawl.png)

## Items

What every item really does in matches, for every hero or just one.

![Items side by side](docs/images/items.png)

- **Usage and wins**: how often it's bought at the ranks you choose, how its buyers do, and whether it helps them win more than what else they could have bought at that moment.
- **Healing, damage, protection and crowd control**: what it does in one match, for each minute it's held, for what it costs, and in all matches of the last 30 days put together. Restorative Shot, for one, heals about 1,400 in a match and 27 billion in a month.
- **Compare**: click up to four items and they stand side by side, with the best of each number marked. Click just one to see which heroes get the most out of it.

The game writes down how much each item heals and hits. What an item blocks, how long it holds enemies and what its stats add are worked out from thousands of matches, so those numbers have a ≈ next to them.

## Match analysis

Type a match ID, or your Steam account to pick from your recent matches, Street Brawl included. The Windows app can also find the matches you watched in the game.

![The match in short](docs/images/match-story.png)

- **The match in short**: the lanes, the soul lead, the biggest swing, who carried and what cost the losing team.
- **Chance to win**: how likely each team was to win at every moment, and the kills, buildings and fights that moved it the most.
- **Player ranking** from 0 to 100, scored by role, with the reasons behind every place.
- **Team fights**: who was there, who wasn't and what they were doing instead, and what the winners made of it.
- **Mid boss, objectives and deaths**: who took what, and which deaths left the team a player short.

![Chance to win](docs/images/chance-to-win.png)

![Titles](docs/images/titles.png)

**Titles** for whoever led the match in something, good or bad.

![Lanes](docs/images/lanes.png)

**Lanes**: souls at 3, 6 and 9 minutes, last hits, denies, trades, guardian damage, camps and boxes, side by side.

![Build timing](docs/images/build-timing.png)

**Builds in the match**: which enemy each item answered, whether resists and healing reduction came in time, and what would have helped.

## My game

Your own matches, read together. You only set your Steam account once.

![Where your minutes go](docs/images/my-game.png)

- **Lessons**: the mistakes that cost you points in more than one of your last 10 or 20 matches, and whether they're getting rarer.
- **Time**: minute by minute, where your time goes (fights, troopers and objectives, camps, moving, the base, waiting, being dead), next to the players you're compared with.
- **Deaths**: every death on one map: when, where and how. Each one is also looked at as a duel.
- **Items**: when you usually buy each item, when they buy it, and what most of them buy that you don't.
- **What to buy**: the items to keep buying on a hero, the ones to swap and the ones worth a try, from your last 90 days.
- **Heroes**: which heroes go better and worse for you than for the average player of your rank and why, plus a few worth a try because they play like your best ones.
- **Growth**: souls, deaths, KDA and last hits on each hero over the last half year, your older matches against the newer ones.
- **Sessions**: how you do in the first match of a sitting and in the fifth, after a win and after a loss, in the morning and at night.
- **Year**: a whole year of your matches. What stands out, every month, the second half next to the first, every hero, and when you win.

Read all your heroes together or just one, and pick who you're compared with: top players, your own rank or one rank up.

![Every death on one map](docs/images/my-game-deaths.png)

![What to buy](docs/images/what-to-buy.png)

![A whole year](docs/images/year.png)

## Data

Hero, item and match data come from the community's [Deadlock API](https://deadlock-api.com). The app isn't affiliated with Valve.

## For developers

Rust engine (`engine/`) and commands (`backend/`), React + TypeScript UI (`src/`). On Windows they run in a Tauri 2 shell (`src-tauri/`), in the browser as WebAssembly (`web/`).

```bash
npm install
npm run tauri dev    # the Windows app
npm run build:web    # the browser version, into dist-web/
```

The browser version needs Rust's target for it: `rustup target add wasm32-unknown-unknown`.

The texts are written in English in the code, and each language has a folder in `src/locales/`. `node scripts/i18n-check.mjs` says what a language is missing.

Pushing a `v*` tag builds, signs and publishes a release through GitHub Actions. The site follows `main` once GitHub Pages is switched on (Settings → Pages → Source: GitHub Actions). See the [changelog](CHANGELOG.md) for what changed in each version.

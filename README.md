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
  <a href="https://github.com/Empera0/Deadlock-BCMA/releases/latest"><b>Download for Windows</b></a>
</p>

---

## Install

1. Download `Deadlock.BCMA_x.y.z_x64-setup.exe` from the [latest release](https://github.com/Empera0/Deadlock-BCMA/releases/latest).
2. Run it. If Windows says it protected your PC, that's only because the installer isn't signed with a paid certificate. Click **More info → Run anyway**.
3. Pick your language. It starts on English, and you can change it later in Settings.
4. Leave the desktop shortcut ticked and finish. The app opens on its own.

The app updates itself. When there's a new version, an **Update** button shows up at the top right.

## Build calculator

![Builder](docs/images/builder.png)

- A shop laid out like the one in the game, with every item's stats and text.
- Stats for any hero at any souls and level: weapon, vitality, spirit, and what they do against a target's health and resists. Click a stat to see where it comes from.
- **Combo**: put abilities, shots, melee and items in order and see the damage, the time to kill and the healing.
- **Misc**: how fast your build clears camps, and what the Unstable Rift gives the team that's behind.
- **Advisor**: which purchase, upgrade or swap helps you most in a fight right now.

## Build generator

![Suggested builds](docs/images/builds.png)

- **Calculated**: pick a playstyle (full kit, gun, spirit, melee or frontline) and the app builds it from scratch, the way a match goes: cheap items in the lane, bigger ones later, selling the cheapest once the slots are full. Each time it buys whatever helps that playstyle most for its souls, with your hero's own abilities counted in.
- **Popular**: the core build top players use on a hero, from the last two weeks of Eternus lobbies, and the items they add when a match calls for them.
- **Master builder**: pick both teams, mark your lane opponents and choose your role. The app builds your hero phase by phase (lane, first rift, second rift, all boons). It looks at what top players of your hero buy at each point, what each item adds to your own numbers and what it answers on the enemy team, and skips what your team already brings. It also tells you why it left the other good items out.

![Master builder](docs/images/master-builder.png)

## Match analysis

Type a match ID, or your Steam account to pick from your recent matches. The app can also find the matches you watched in the game.

![The match in short](docs/images/match-story.png)

- **The match in short**: the lanes, the soul lead, the biggest swing, who carried and what cost the losing team.
- **Player ranking** from 0 to 100, scored by role, with the reasons behind every place.
- **Team fights**: who was there, who wasn't and what they were doing instead, and what the winners made of it.
- **Mid boss, objectives and deaths**: who took what, and which deaths left the team a player short.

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
- **Heroes**: which heroes go better and worse for you than for the average player of your rank and why, plus a few worth a try because they play like your best ones.
- **Growth**: souls, deaths, KDA and last hits on each hero over the last half year, your older matches against the newer ones.
- **Sessions**: how you do in the first match of a sitting and in the fifth, after a win and after a loss, in the morning and at night.

Read all your heroes together or just one, and pick who you're compared with: top players, your own rank or one rank up.

![Every death on one map](docs/images/my-game-deaths.png)

## Data

Hero, item and match data come from the community's [Deadlock API](https://deadlock-api.com). The app isn't affiliated with Valve.

## For developers

Rust engine (`engine/`), Tauri 2 shell (`src-tauri/`), React + TypeScript UI (`src/`).

```bash
npm install
npm run tauri dev
```

The texts are written in English in the code, and each language has a folder in `src/locales/`. `node scripts/i18n-check.mjs` says what a language is missing.

Pushing a `v*` tag builds, signs and publishes a release through GitHub Actions. See the [changelog](CHANGELOG.md) for what changed in each version.

import { useEffect, useState } from "react";
import { WEB } from "#platform";
import { t } from "../i18n";
import { linked } from "../share";
import { SEARCH_KEYS } from "./CommandPalette";
import Overlay from "./Overlay";
import { marked } from "./marked";

const SEEN_KEY = "guide-seen";

export type GuideTopic = "start" | "build" | "generator" | "draft" | "live" | "heroes" | "items" | "mygame" | "match" | "setup" | "settings";

interface Step {
  title: string;
  body: string;
}

type Topic = { key: GuideTopic; title: string; intro: string; steps: Step[] };

/** What only the Windows app has is left out of the browser version. */
const windows = <T,>(...parts: T[]): T[] => (WEB ? [] : parts);

/** The guide's texts, with `code` and **bold** as in Markdown. */
const TOPICS: Topic[] = [
  {
    key: "start",
    title: t("Getting started"),
    intro: t("Deadlock BCMA makes builds from the game's own numbers and from what top players buy, and helps you learn from your matches. The main screens are in the menu at the top. Ctrl K finds any hero, item, ability or screen.").replace("Ctrl K", SEARCH_KEYS),
    steps: [
      {
        title: t("Build maker"),
        body: t(
          "Put a build together item by item and see what it does: damage, health, resists, a fight against a target and the order to upgrade your abilities in.",
        ),
      },
      {
        title: t("Build generator"),
        body: t(
          "Let the app build for you. Take the popular build of top players, or tell the Master builder who you're up against and get a build made for that match.",
        ),
      },
      {
        title: t("Draft"),
        body: t(
          "While heroes are being picked: who does well into the enemy picks, who fits your team and who the enemy will probably ban.",
        ),
      },
      {
        title: t("Hero tiers"),
        body: t(
          "How every hero is doing at the ranks you choose: wins, picks, bans and what their players average.",
        ),
      },
      {
        title: t("Items"),
        body: t(
          "What every item does in real matches: how often it's bought, whether it wins games, and how much it heals, hits, blocks and stuns, in one match and in all of them. Put up to four side by side.",
        ),
      },
      {
        title: t("My game"),
        body: t(
          "Your last 10 or 20 matches, read together: the mistakes that keep coming back, where your minutes go, where you die, when your items come and which heroes suit you.",
        ),
      },
      {
        title: t("Match analysis"),
        body: t(
          "Open any match by its number, or your recent ones by your Steam account. See how it went, why you died and what the build was missing.",
        ),
      },
      {
        title: t("First thing to set up"),
        body: WEB
          ? t("Type your Steam account ID in **Settings**. Draft then counts your own record on each hero, and My game and Match analysis open on your matches.")
          : t(
              "Add `-condebug` to Deadlock's launch options in Steam (Properties, Launch Options). The app can then tell which match you're in from the game's console log, find your account on its own and make a build for your match as it starts. The rest is under **Setup**.",
            ),
      },
      {
        title: t("Open this guide again"),
        body: t(
          "The ? at the top right opens the guide at the screen you're on.",
        ),
      },
    ],
  },
  {
    key: "build",
    title: t("Build maker"),
    intro: t("Your build, with every number worked out."),
    steps: [
      {
        title: t("Pick a hero and set the souls"),
        body: t(
          "Click the hero at the top left to change it. Your level and ability points follow the souls. Leave the souls empty and they follow what your items cost.",
        ),
      },
      {
        title: t("Buy items"),
        body: t(
          "Click an item in the shop to buy it, click it again to sell it. You can search by name, by stat or by what an item does. The purchase order bar shows your build in order. There you can switch on effects that only work sometimes, put an imbue item into an ability, and move or remove items.",
        ),
      },
      {
        title: t("Read the tabs on the right"),
        body: t(
          "**Stats**: every stat and where it comes from, the next item worth buying and the upgrade order for your abilities. **Combo**: line up abilities, shooting, melee and items, and see step by step what they do to a target and which heroes they kill at minutes 10, 20 and 30. Below that you see which heroes kill you by then, and the item that saves you from most of them. **Misc**: how fast the build clears camps, and the Unstable Rift. **Compare**: your build next to a saved one or a friend's.",
        ),
      },
      {
        title: t("Buy, upgrade or sell"),
        body: t(
          "At the bottom of the Stats tab, the advisor tells you which purchase, upgrade or swap helps you most in a fight. It measures, it doesn't guess.",
        ),
      },
      {
        title: t("Save and share"),
        body: t(
          "Save a build under a name next to the purchase order, or press Share to copy a link to it. Your friend sees the build in the browser, with nothing to install. To open a link yourself, press Deadlock builds at the top and paste it. That's also where you find builds made in the game, by their name or number or among the ones people play most. You see how often they win, what their players really buy and what to change. Picture makes an image of the build that you can paste into a chat.",
        ),
      },
    ],
  },
  {
    key: "generator",
    title: t("Build generator"),
    intro: t("Builds made for you: the popular one, or one made for your match."),
    steps: [
      {
        title: t("Popular"),
        body: t(
          "What top players of the hero buy in each phase, how often they buy it and how often they win with it. The core build is what nearly all of them buy.",
        ),
      },
      {
        title: t("Master builder"),
        body: t(
          "Enter the enemy team. Add your own team and who's in your lane too, if you know them. The app then builds phase by phase from three things: what top players buy, what each item adds to your own fight and what answers the enemy team.",
        ),
      },
      {
        title: t("Role and damage"),
        body: t(
          "Your role is carry, tempo, support or frontline. On auto, the teams decide. Your damage is gun, spirit, hybrid or melee. On auto, it's what top players of the hero play. Pick spirit on a gun hero and you still get a spirit build.",
        ),
      },
      {
        title: t("Counter items"),
        body: t(
          "Items with the Counter tag are there because of the enemy team: healing reduction against healers, an answer to their stuns, bullet resist against guns. They come at the end of their phase.",
        ),
      },
      {
        title: t("Why not something else?"),
        body: t(
          "Under each phase you'll find the best items you don't buy and why: fewer players buy them, they add less to you, they answer the enemy team worse, or they cost too much.",
        ),
      },
      ...windows({
        title: t("Your live match"),
        body: t(
          "With -condebug set, Load my live match fills in both teams about a minute after the match starts. Watch for my match does it by itself in every match while the screen is open. The lobby list shows everyone's rank, their record on the hero and who they queued with.",
        ),
      }),
      {
        title: t("How items are measured"),
        body: t(
          "In a team fight. An ability that hits an area counts once for every enemy it usually hits, which comes from match replays. A stun counts for as long as the enemy can't fight back.",
        ),
      },
    ],
  },
  {
    key: "draft",
    title: t("Draft"),
    intro: t("Who to pick while the draft is on."),
    steps: [
      {
        title: t("Enter the picks"),
        body: WEB
          ? t("Add the enemy's picks and your team's as they come in, and the bans too.")
          : t("Add the enemy's picks and your team's as they come in, and the bans too. With -condebug set, Load my live match fills them in from the game."),
      },
      {
        title: t("Pick the ranks"),
        body: t(
          "Win rates come from everyone's matches over the last 30 days, at the ranks you choose at the top. You don't need any matches of your own.",
        ),
      },
      {
        title: t("Read the list"),
        body: t(
          "Heroes are ranked by how they do into the enemy picks and in your lane. Each line says what counted and how many matches are behind it. Click a hero to add it to the team that's picked at the top.",
        ),
      },
      {
        title: t("Fit with the heroes you've added"),
        body: t(
          "For each hero you've added, the table shows how every other hero does next to them (on your team) or against them (on the enemy team). Green and red show what's left after how strong the heroes are on their own.",
        ),
      },
      {
        title: t("Your own record"),
        body: t(
          "Add your Steam account ID and your own record on each hero counts too. It's up to you.",
        ),
      },
      {
        title: t("Then build"),
        body: t(
          "Found your hero? Open the Master builder from here and both teams come along.",
        ),
      },
    ],
  },
  ...windows<Topic>({
    key: "live",
    title: t("Live"),
    intro: t("Your match, found by itself as it starts."),
    steps: [
      {
        title: t("Nothing to click"),
        body: t(
          "With -condebug set, the app sees in the game's console log that a match has started and opens this screen.",
        ),
      },
      {
        title: t("The lobby"),
        body: t(
          "Both teams, player by player: hero, rank, record on the hero, most played heroes, streaks and who probably queued together. It's read once at the start, from the match's broadcast. If Valve isn't broadcasting the match, the teams can't be read.",
        ),
      },
      {
        title: t("A note on your hero"),
        body: t(
          "Your last matches on the hero you're playing: how many you won, the mistake that keeps coming back so you can watch for it this time, and when your items usually come.",
        ),
      },
      {
        title: t("Your lane"),
        body: t(
          "How your hero does against each enemy in your lane, when they're strongest and what players buy against them. Plan my build opens the Master builder with both teams.",
        ),
      },
      {
        title: "Street Brawl",
        body: t(
          "In a Street Brawl match you get a different screen: what to pick on your hero before each round, and where your ability points go.",
        ),
      },
    ],
  }),
  {
    key: "heroes",
    title: t("Hero tiers"),
    intro: t("How every hero is doing at the ranks you choose, from the last 30 days of matches."),
    steps: [
      {
        title: t("Pick the ranks"),
        body: t(
          "It's the same range as on the Draft screen. Change it on one and it changes on the other.",
        ),
      },
      {
        title: "Street Brawl",
        body: t(
          "Switch to Street Brawl at the top and every list is about that mode. A hero's page then says which of the items you're offered to take, and where your ability points go.",
        ),
      },
      {
        title: t("Tiers"),
        body: t(
          "Each hero is compared with the average hero. S and A clearly win more, C and D clearly win less. A hero few people play is pulled toward 50%, so a lucky run doesn't put it on top.",
        ),
      },
      {
        title: t("A hero's page"),
        body: t(
          "Click a hero to see their numbers, who they're strong and weak against, what to buy against them, their best teammates and their popular build. You can open the build from there.",
        ),
      },
      {
        title: t("My heroes and Patch effect"),
        body: t(
          "My heroes puts your own numbers next to the average player's at your rank. Patch effect shows which heroes and items win or get picked more since the last patch.",
        ),
      },
    ],
  },
  {
    key: "items",
    title: t("Items"),
    intro: t("What every item does in real matches, and how it holds up next to the others."),
    steps: [
      {
        title: t("Does it win games?"),
        body: t(
          "The win rate alone can fool you: expensive items are bought by players who are already ahead. **Helps win** puts each purchase next to what else its buyer could have bought at that moment. +1 means one more win in 100 matches. In Street Brawl nobody buys anything, so it's how far an item's win rate is from the others at its cost.",
        ),
      },
      {
        title: t("What does it do?"),
        body: t(
          "**Healing**, **Damage**, **Protection** and **Crowd control** show what an item does in one match, for each minute it's held, for what it costs, and added up over every match of the last 30 days. Click a column to sort by it.",
        ),
      },
      {
        title: t("Numbers with ≈"),
        body: t(
          "The game writes down how much an item heals and hits. It doesn't say which item blocked the damage, held an enemy or made your gun stronger. The app works that out from thousands of matches, so take a number with ≈ as a rough one.",
        ),
      },
      {
        title: t("Compare items"),
        body: t(
          "Click an item to see everything about it, and the heroes that get the most out of it. Click more items and they stand side by side, with the best of each number marked.",
        ),
      },
      {
        title: t("One hero, or your ranks"),
        body: t(
          "Pick a hero at the top and every number is about that hero. The ranks change how often an item is bought and how its buyers do. What an item does in a match is measured over all ranks.",
        ),
      },
    ],
  },
  {
    key: "mygame",
    title: t("My game"),
    intro: t("What your own matches say about you."),
    steps: [
      {
        title: t("Your account"),
        body: t(
          "Type your Steam account ID once and the screen reads your last 10 or 20 matches. They stay on this computer, so it's quick the next time.",
        ),
      },
      {
        title: t("Just one hero"),
        body: t(
          "Pick a hero on the left and lessons, time, deaths and items only look at your matches on that hero.",
        ),
      },
      {
        title: t("What to buy"),
        body: t(
          "Your last 90 days on one hero next to other players on it: what to keep buying, what to change and what's worth a try.",
        ),
      },
      {
        title: t("Who you're compared with"),
        body: t(
          "Top players, your own rank, one rank up or any rank you like. Players just above you show the gaps you can close first.",
        ),
      },
      {
        title: t("Lessons"),
        body: t(
          "The mistakes that cost you points in more than one match, the most common first, and whether they're getting rarer. Open one of those matches to see it for yourself.",
        ),
      },
      {
        title: t("Time"),
        body: t(
          "Minute by minute, where your time goes: fighting heroes, troopers and objectives, camps, moving, the base, waiting and being dead. The row below shows the players you're compared with, and the biggest gaps come first.",
        ),
      },
      {
        title: t("Deaths"),
        body: t(
          "All your deaths on one map with your base at the bottom: when, where and how. Why do I die? looks at each of them as a duel.",
        ),
      },
      {
        title: t("Items"),
        body: t(
          "For each hero you played at least twice: when you usually buy each item, when the players you're compared with buy it, and what most of them buy that you didn't. If an item came late because you bought something else first, it says so.",
        ),
      },
      {
        title: t("Heroes"),
        body: t(
          "Which heroes go better and worse for you than for the average player of your rank and why, plus a few worth a try because they play like your best ones.",
        ),
      },
      {
        title: t("Growth"),
        body: t(
          "Souls, deaths, KDA and last hits on each hero over the last half year, and whether your newer matches are clearly better than the older ones.",
        ),
      },
      {
        title: t("Sessions"),
        body: t(
          "How you do in the first match of a sitting and in the fifth, after a win and after a loss, in the morning and at night.",
        ),
      },
      {
        title: t("Year"),
        body: t(
          "A whole year: what stands out, every month, the second half next to the first, every hero, and when you win. Only what luck hardly explains is pointed out. You can pick an older year on the left.",
        ),
      },
    ],
  },
  {
    key: "match",
    title: t("Match analysis"),
    intro: t("What happened in a match, and what to do differently next time."),
    steps: [
      {
        title: t("Open a match"),
        body: t(
          "Type a match number, or your Steam account ID for your recent matches. A match you've opened stays on this computer.",
        ),
      },
      ...windows({
        title: t("Right after a match"),
        body: t(
          "When your match ends, a small card shows how it went, what cost you the most and whether the same thing came up in your earlier matches. You can turn it off in Settings.",
        ),
      }),
      {
        title: t("The match in short"),
        body: t(
          "The story comes first: the lanes, the soul lead, where it turned and who carried. Then each player: build timing, the team fights they joined and missed, map play, objectives and titles.",
        ),
      },
      {
        title: t("Chance to win"),
        body: t(
          "How likely each team was to win at every moment, and the kills, buildings and fights that moved it the most. Click one to watch it in the replay.",
        ),
      },
      {
        title: t("Deaths"),
        body: t(
          "Every death, where it happened and who was around. Caught alone means you were outside a team fight with no teammate near. Outnumbered in lane is a gank in your own lane, and that one isn't on you.",
        ),
      },
      {
        title: t("Why did you die?"),
        body: t(
          "Each death is looked at as a duel: how fast the killer's full fight kills you and how fast yours would have killed them, with the builds you both had. The items listed would have turned the duel or changed it the most. Ones that only keep you alive a second longer are left out.",
        ),
      },
      {
        title: t("Next to top players"),
        body: t(
          "When you bought each item, next to when top players of your hero buy it: early, on time, late or very late. You also see what most of them buy that you never did. If you rushed an item to answer someone, the ones after it come later. That delay isn't held against you.",
        ),
      },
      {
        title: t("From the replay"),
        body: t(
          "If Valve kept the replay, press Study the replay. You'll see every hit of the last ten seconds before each death (who, with what, how much health was left) and every stun, sleep, silence or hold on you. For your own abilities, you'll see how many enemies a cast caught and how many it usually catches. What counts is what a cast did, not how often you used it.",
        ),
      },
      {
        title: t("Why you die over many matches"),
        body: t(
          "From the list of your recent matches: who kills you most, with what kind of damage, and which item would have helped most often.",
        ),
      },
      {
        title: t("Open the build"),
        body: t(
          "Open final build in the builder loads a player's build from that match into the Build maker.",
        ),
      },
      {
        title: t("Share a match"),
        body: t(
          "Share copies a link to the match. Whoever opens it sees the same analysis in the browser, on the player you were looking at. Picture makes an image of the match that you can paste into a chat.",
        ),
      },
    ],
  },
  WEB
    ? {
        key: "setup",
        title: t("Setup"),
        intro: t("What stays in your browser, and how to keep it."),
        steps: [
          {
            title: t("Settings"),
            body: t(
              "Everything you set once is on the Settings screen: the language, your Steam account ID, the look of the app and the Master builder's role and damage. Both the short ID and the long 7656… one work. To look at someone else's matches, type their ID on Match analysis. Yours stays as it is.",
            ),
          },
          {
            title: t("Your builds"),
            body: t(
              "Your settings, saved builds and the matches you've opened are kept in this browser, not on a server. Clearing its data deletes them, and Safari does that by itself when you don't come by for a week. Save a backup in Settings now and then. The Windows app can open it too.",
            ),
          },
          {
            title: t("Updates"),
            body: t("This page is always the newest version. After a patch, the round arrow at the top right (Update data) gets the latest heroes and items."),
          },
        ],
      }
    : {
        key: "setup",
        title: t("Setup"),
        intro: t("What the app needs from your computer and from the game."),
        steps: [
          {
            title: "-condebug",
            body: t(
              "In Steam, open Deadlock's Properties, add `-condebug` to Launch Options and start the game again. The game then keeps a console log, and the app reads two things from it: the match you're in and the account you play on. Live, Watch for my match and sharing your matches need it.",
            ),
          },
          {
            title: t("Settings"),
            body: t(
              "Everything you set once is on the Settings screen and stays on this computer: the language, your Steam account ID, the look of the app, the Master builder's role and damage and what runs in the background. Both the short ID and the long 7656… one work, and with -condebug the app offers the one you're signed in to. To look at someone else's matches, type their ID on Match analysis. Yours stays as it is.",
            ),
          },
          {
            title: t("Share my finished matches"),
            body: t(
              "You'll find it in Settings. When a match ends, the app asks deadlock-api for it. The service then keeps the match, and its replay if Valve has one, so it can be studied. Matches you open in the game are offered too, with where Valve serves them. Only these numbers are sent. Untick it to stop.",
            ),
          },
          {
            title: t("Updates"),
            body: t(
              "The app updates itself and tells you what's new. After a patch, the round arrow at the top right (Update data) gets the latest heroes and items.",
            ),
          },
        ],
      },
];

/** The guide: how to use each screen, opened on the first start and from the ? at the top right any time. */
export default function Guide({ open, topic, onClose, onTopic }: { open: boolean; topic: GuideTopic; onClose: () => void; onTopic: (t: GuideTopic) => void }) {
  if (!open) return null;
  // The Settings screen is explained under Setup.
  const shown = TOPICS.find((x) => x.key === (topic === "settings" ? "setup" : topic)) ?? TOPICS[0];
  return (
    <Overlay onClose={onClose}>
      <div className="whats-new guide" role="dialog" aria-label={t("Guide")}>
        <div className="whats-new-head">
          <b>{t("Guide")}</b>
          <button className="ghost small" onClick={onClose}>
            {t("Close")}
          </button>
        </div>
        <div className="guide-body">
          <nav className="guide-topics">
            {TOPICS.map((x) => (
              <button key={x.key} className={"ghost small" + (x.key === shown.key ? " on" : "")} onClick={() => onTopic(x.key)}>
                {x.title}
              </button>
            ))}
          </nav>
          <section className="whats-new-body">
            <h3>{shown.title}</h3>
            <p className="muted">{shown.intro}</p>
            <ol className="guide-steps">
              {shown.steps.map((s) => (
                <li key={s.title}>
                  <b>{s.title}</b>
                  <p>{marked(s.body)}</p>
                </li>
              ))}
            </ol>
          </section>
        </div>
      </div>
    </Overlay>
  );
}

/** Whether the guide should open on its own: the first time the app starts, but not in front of what a friend sent. */
export function useFirstStart(open: () => void) {
  useEffect(() => {
    if (linked()) return;
    try {
      if (localStorage.getItem(SEEN_KEY)) return;
      localStorage.setItem(SEEN_KEY, "1");
    } catch {
      return;
    }
    open();
  }, []);
}

/** A ? that opens the guide at a screen's topic. */
export function GuideButton({ onOpen }: { onOpen: () => void }) {
  return (
    <button className="ghost small guide-button" onClick={onOpen} title={t("How to use this screen")}>
      ?
    </button>
  );
}

export function useGuide(): { open: boolean; topic: GuideTopic; show: (t?: GuideTopic) => void; close: () => void; setTopic: (t: GuideTopic) => void } {
  const [open, setOpen] = useState(false);
  const [topic, setTopic] = useState<GuideTopic>("start");
  return {
    open,
    topic,
    show: (t) => {
      setTopic(t ?? "start");
      setOpen(true);
    },
    close: () => setOpen(false),
    setTopic,
  };
}

import { ReactNode, useEffect, useState } from "react";
import { LANG, t } from "../i18n";

const SEEN_KEY = "guide-seen";

export type GuideTopic = "start" | "build" | "generator" | "draft" | "live" | "heroes" | "mygame" | "match" | "setup" | "settings";

interface Step {
  title: string;
  body: ReactNode;
}

type Topic = { key: GuideTopic; title: string; intro: string; steps: Step[] };

/** The guide in English. The Turkish one is TOPICS_TR, with the same topics and steps. */
const TOPICS_EN: Topic[] = [
  {
    key: "start",
    title: "Getting started",
    intro: "Deadlock BCMA makes builds from the game's own numbers and from what top players buy, and helps you learn from your matches. The main screens are in the menu at the top. Ctrl K jumps to any screen or hero.",
    steps: [
      { title: "Build maker", body: "Put a build together item by item and see what it does: damage, health, resists, a fight against a target and the order to upgrade your abilities in." },
      { title: "Build generator", body: "Let the app build for you. Take the popular build of top players, or tell the Master builder who you're up against and get a build made for that match." },
      { title: "Draft", body: "While heroes are being picked: who does well into the enemy picks, who fits your team and who the enemy will probably ban." },
      { title: "Hero tiers", body: "How every hero is doing at the ranks you choose: wins, picks, bans and what their players average." },
      { title: "My game", body: "Your last 10 or 20 matches, read together: the mistakes that keep coming back, where your minutes go, where you die, when your items come and which heroes suit you." },
      { title: "Match analysis", body: "Open any match by its number, or your recent ones by your Steam account. See how it went, why you died and what the build was missing." },
      {
        title: "First thing to set up",
        body: (
          <>
            Add <code>-condebug</code> to Deadlock's launch options in Steam (Properties, Launch Options). The app can then tell which match you're in from the game's
            console log, find your account on its own and make a build for your match as it starts. The rest is under <b>Setup</b>.
          </>
        ),
      },
      { title: "Open this guide again", body: "The ? at the top right opens the guide at the screen you're on." },
    ],
  },
  {
    key: "build",
    title: "Build maker",
    intro: "Your build, with every number worked out.",
    steps: [
      { title: "Pick a hero and set the souls", body: "Click the hero at the top left to change it. Your level and ability points follow the souls. Leave the souls empty and they follow what your items cost." },
      {
        title: "Buy items",
        body: "Click an item in the shop to buy it, click it again to sell it. You can search by name, by stat or by what an item does. The bar at the top shows your build in order. There you can switch on effects that only work sometimes, put an imbue item into an ability, and move or remove items.",
      },
      {
        title: "Read the tabs on the right",
        body: (
          <>
            <b>Stats</b>: every stat and where it comes from, the next item worth buying and the upgrade order for your abilities. <b>Combo</b>: line up abilities, shooting,
            melee and items, and see step by step what they do to a target. <b>Misc</b>: how fast the build clears camps, and the Unstable Rift. <b>Compare</b>: your build
            next to a saved one or a friend's.
          </>
        ),
      },
      { title: "Buy, upgrade or sell", body: "At the bottom of the Stats tab, the advisor tells you which purchase, upgrade or swap helps you most in a fight. It measures, it doesn't guess." },
      { title: "Save and share", body: "Save a build under a name, or copy its code (BCMA1.…) and send it to a friend. To open a code, paste it into the bar. Picture makes an image of the build that you can paste into a chat." },
    ],
  },
  {
    key: "generator",
    title: "Build generator",
    intro: "Builds made for you: the popular one, or one made for your match.",
    steps: [
      { title: "Popular", body: "What top players of the hero buy in each phase, how often they buy it and how often they win with it. The core build is what nearly all of them buy." },
      {
        title: "Master builder",
        body: "Enter the enemy team. Add your own team and who's in your lane too, if you know them. The app then builds phase by phase from three things: what top players buy, what each item adds to your own fight and what answers the enemy team.",
      },
      {
        title: "Role and damage",
        body: "Your role is carry, tempo, support or frontline. On auto, the teams decide. Your damage is gun, spirit, hybrid or melee. On auto, it's what top players of the hero play. Pick spirit on a gun hero and you still get a spirit build.",
      },
      {
        title: "Counter items",
        body: "Items with the Counter tag are there because of the enemy team: healing reduction against healers, an answer to their stuns, bullet resist against guns. They come at the end of their phase.",
      },
      {
        title: "Why not something else?",
        body: "Under each phase you'll find the best items you don't buy and why: fewer players buy them, they add less to you, they answer the enemy team worse, or they cost too much.",
      },
      {
        title: "Your live match",
        body: "With -condebug set, Load my live match fills in both teams about a minute after the match starts. Watch for my match does it by itself in every match while the screen is open. The lobby list shows everyone's rank, their record on the hero and who they queued with.",
      },
      {
        title: "How items are measured",
        body: "In a team fight. An ability that hits an area counts once for every enemy it usually hits, which comes from match replays. A stun counts for as long as the enemy can't fight back.",
      },
    ],
  },
  {
    key: "draft",
    title: "Draft",
    intro: "Who to pick while the draft is on.",
    steps: [
      { title: "Enter the picks", body: "Add the enemy's picks and your team's as they come in, and the bans too. With -condebug set, Load my live match fills them in from the game." },
      { title: "Pick the ranks", body: "Win rates come from everyone's matches over the last 30 days, at the ranks you choose at the top. You don't need any matches of your own." },
      { title: "Read the list", body: "Heroes are ranked by how they do into the enemy picks and in your lane. Each line says what counted and how many matches are behind it." },
      { title: "Fit with the heroes you've added", body: "For each hero you've added, the table shows how every other hero does next to them (on your team) or against them (on the enemy team). Green and red show what's left after how strong the heroes are on their own." },
      { title: "Your own record", body: "Add your Steam account ID and your own record on each hero counts too. It's up to you." },
      { title: "Then build", body: "Found your hero? Open the Master builder from here and both teams come along." },
    ],
  },
  {
    key: "live",
    title: "Live",
    intro: "Your match, found by itself as it starts.",
    steps: [
      { title: "Nothing to click", body: "With -condebug set, the app sees in the game's console log that a match has started and opens this screen." },
      { title: "The lobby", body: "Both teams, player by player: hero, rank, record on the hero, most played heroes, streaks and who probably queued together. It's read once at the start, from the match's broadcast. If Valve isn't broadcasting the match, the teams can't be read." },
      { title: "A note on your hero", body: "Your last matches on the hero you're playing: how many you won, the mistake that keeps coming back so you can watch for it this time, and when your items usually come." },
      { title: "Your lane", body: "How your hero does against each enemy in your lane, when they're strongest and what players buy against them. Plan my build opens the Master builder with both teams." },
    ],
  },
  {
    key: "heroes",
    title: "Hero tiers",
    intro: "How every hero is doing at the ranks you choose, from the last 30 days of matches.",
    steps: [
      { title: "Pick the ranks", body: "It's the same range as on the Draft screen. Change it on one and it changes on the other." },
      { title: "Tiers", body: "Each hero is compared with the average hero. S and A clearly win more, C and D clearly win less. A hero few people play is pulled toward 50%, so a lucky run doesn't put it on top." },
      { title: "A hero's page", body: "Click a hero to see their numbers, who they're strong and weak against, their best teammates and their popular build. You can open the build from there." },
      { title: "Items", body: "The Items tab ranks the shop at the same ranks, for every hero or just one: win rate, how many players buy it and when. Items are compared with others at the same price, because expensive ones are bought by players who are already ahead." },
      { title: "My heroes and Patch effect", body: "My heroes puts your own numbers next to the average player's at your rank. Patch effect shows which heroes and items win or get picked more since the last patch." },
    ],
  },
  {
    key: "mygame",
    title: "My game",
    intro: "What your own matches say about you.",
    steps: [
      { title: "Your account", body: "Type your Steam account ID once and the screen reads your last 10 or 20 matches. They stay on this computer, so it's quick the next time." },
      { title: "One hero at a time", body: "Pick a hero on the left and lessons, time, deaths and items only look at your matches on that hero." },
      { title: "Who you're compared with", body: "Top players, your own rank, one rank up or any rank you like. Players just above you show the gaps you can close first." },
      { title: "Lessons", body: "The mistakes that cost you points in more than one match, the most common first, and whether they're getting rarer. Open one of those matches to see it for yourself." },
      { title: "Time", body: "Minute by minute, where your time goes: fighting heroes, troopers and objectives, camps, moving, the base, waiting and being dead. The row below shows the players you're compared with, and the biggest gaps come first." },
      { title: "Deaths", body: "All your deaths on one map with your base at the bottom: when, where and how. Why do I die? looks at each of them as a duel." },
      { title: "Items", body: "For each hero you played at least twice: when you usually buy each item, when the players you're compared with buy it, and what most of them buy that you didn't. If an item came late because you bought something else first, it says so." },
      { title: "Heroes", body: "Which heroes go better and worse for you than for the average player of your rank and why, plus a few worth a try because they play like your best ones." },
      { title: "Growth", body: "Souls, deaths, KDA and last hits on each hero over the last half year, and whether your newer matches are clearly better than the older ones." },
      { title: "Sessions", body: "How you do in the first match of a sitting and in the fifth, after a win and after a loss, in the morning and at night." },
    ],
  },
  {
    key: "match",
    title: "Match analysis",
    intro: "What happened in a match, and what to do differently next time.",
    steps: [
      { title: "Open a match", body: "Type a match number, or your Steam account ID for your recent matches. A match you've opened stays on this computer." },
      { title: "Right after a match", body: "When your match ends, a small card shows how it went, what cost you the most and whether the same thing came up in your earlier matches. You can turn it off in Settings." },
      { title: "The match in short", body: "The story comes first: the lanes, the soul lead, where it turned and who carried. Then each player: build timing, the team fights they joined and missed, map play, objectives and titles." },
      {
        title: "Deaths",
        body: "Every death, where it happened and who was around. Caught alone means you were outside a team fight with no teammate near. Outnumbered in lane is a gank in your own lane, and that one isn't on you.",
      },
      {
        title: "Why did you die?",
        body: "Each death is looked at as a duel: how fast the killer's full fight kills you and how fast yours would have killed them, with the builds you both had. The items listed would have turned the duel or changed it the most. Ones that only keep you alive a second longer are left out.",
      },
      {
        title: "Next to top players",
        body: "When you bought each item, next to when top players of your hero buy it: early, on time, late or very late. You also see what most of them buy that you never did. If you rushed an item to answer someone, the ones after it come later. That delay isn't held against you.",
      },
      {
        title: "From the replay",
        body: "If Valve kept the replay, press Study the replay. You'll see every hit of the last ten seconds before each death (who, with what, how much health was left) and every stun, sleep, silence or hold on you. For your own abilities, you'll see how many enemies a cast caught and how many it usually catches. What counts is what a cast did, not how often you used it.",
      },
      { title: "Why you die over many matches", body: "From the list of your recent matches: who kills you most, with what kind of damage, and which item would have helped most often." },
      { title: "Open the build", body: "Open final build in the builder loads a player's build from that match into the Build maker." },
    ],
  },
  {
    key: "setup",
    title: "Setup",
    intro: "What the app needs from your computer and from the game.",
    steps: [
      {
        title: "-condebug",
        body: (
          <>
            In Steam, open Deadlock's Properties, add <code>-condebug</code> to Launch Options and start the game again. The game then keeps a console log, and the app
            reads two things from it: the match you're in and the account you play on. Live, Watch for my match and sharing your matches need it.
          </>
        ),
      },
      {
        title: "Settings",
        body: "Everything you set once is on the Settings screen and stays on this computer: the language, your Steam account ID, the look of the app, the Master builder's role and damage and what runs in the background. Both the short ID and the long 7656… one work, and with -condebug the app offers the one you're signed in to. To look at someone else's matches, type their ID on Match analysis. Yours stays as it is.",
      },
      {
        title: "Share my finished matches",
        body: "You'll find it in Settings. When a match ends, the app asks deadlock-api for it. The service then keeps the match, and its replay if Valve has one, so it can be studied. Matches you open in the game are offered too, with where Valve serves them. Only these numbers are sent. Untick it to stop.",
      },
      { title: "Updates", body: "The app updates itself and tells you what's new. After a patch, the round arrow at the top right (Update data) gets the latest heroes and items." },
    ],
  },
];

/** The guide in Turkish. Its labels are the ones on the screens (locales/tr.ts). */
const TOPICS_TR: Topic[] = [
  {
    key: "start",
    title: "Başlarken",
    intro: "Deadlock BCMA, oyunun kendi sayılarından ve en iyi oyuncuların aldıklarından build çıkarır, maçlarından ders çıkarmana yardım eder. Ana ekranlar üstteki menüde. Ctrl K ile istediğin ekrana ya da heroya atlayabilirsin.",
    steps: [
      { title: "Build kur", body: "Eşya eşya bir build kur ve ne yaptığını gör: hasar, sağlık, dirençler, bir hedefe karşı savaş ve yetenekleri hangi sırayla yükselteceğin." },
      { title: "Build önerici", body: "Build'i uygulama kursun. İster en iyi oyuncuların popüler build'ini al, ister Usta build'e rakiplerini söyle, o maça göre bir build çıksın." },
      { title: "Hero seçimi", body: "Herolar seçilirken bak: kim rakiplere karşı iyi, kim takımına uyuyor, rakip büyük ihtimalle kimi banlar." },
      { title: "Hero sıralaması", body: "Seçtiğin rütbelerde her hero ne durumda: ne kadar kazanıyor, ne sıklıkla seçiliyor ve banlanıyor, oyuncuları ortalama ne yapıyor." },
      { title: "Oyunum", body: "Son 10 ya da 20 maçına birlikte bakılır: sürekli tekrar eden hataların, dakikalarının nereye gittiği, nerede öldüğün, eşyalarının ne zaman geldiği ve sana uyan herolar." },
      { title: "Maç analizi", body: "İstediğin maçı numarasıyla, kendi son maçlarını Steam hesabınla aç. Maç nasıl geçti, neden öldün, build'de ne eksikti, hepsi orada." },
      {
        title: "İlk yapacağın ayar",
        body: (
          <>
            Steam'de Deadlock'un başlatma seçeneklerine <code>-condebug</code> ekle (Özellikler, Başlatma Seçenekleri). Böylece uygulama hangi maçta olduğunu oyunun
            konsol kaydından anlar, hesabını kendisi bulur ve maç başlarken sana build hazırlar. Gerisi <b>Kurulum</b> bölümünde.
          </>
        ),
      },
      { title: "Bu rehberi tekrar aç", body: "Sağ üstteki ? rehberi bulunduğun ekranın bölümünde açar." },
    ],
  },
  {
    key: "build",
    title: "Build kur",
    intro: "Senin build'in, bütün sayıları hesaplanmış hâlde.",
    steps: [
      { title: "Hero seç, ruhu ayarla", body: "Heroyu değiştirmek için sol üstte ona tıkla. Seviyen ve yetenek puanların ruha göre belirlenir. Ruhu boş bırakırsan eşyalarının fiyatına göre ayarlanır." },
      {
        title: "Eşya al",
        body: "Dükkânda bir eşyaya tıklarsan alırsın, tekrar tıklarsan satarsın. İsimle, değerle ya da eşyanın yaptığı işle arayabilirsin. Üstteki çubuk build'ini sırayla gösterir. Orada bazen çalışan etkileri açabilir, aktarılan bir eşyayı bir yeteneğe koyabilir, eşyaların yerini değiştirebilir ya da çıkarabilirsin.",
      },
      {
        title: "Sağdaki sekmeler",
        body: (
          <>
            <b>Değerler</b>: her değer ve nereden geldiği, alınmaya değer sıradaki eşya ve yeteneklerinin yükseltme sırası. <b>Kombo</b>: yetenekleri, ateşi, yakın dövüşü ve
            eşyaları sıraya diz, bir hedefe adım adım ne yaptıklarını gör. <b>Diğer</b>: build'in kampları ne kadar hızlı kestiği ve yarık (Unstable Rift). <b>Karşılaştır</b>:
            build'in, kayıtlı bir build'in ya da arkadaşınınkinin yanında.
          </>
        ),
      },
      { title: "Al, yükselt ya da sat", body: "Değerler sekmesinin altındaki öneri kutusu, savaşta sana en çok hangi alımın, yükseltmenin ya da değişimin yarayacağını söyler. Tahmin etmez, ölçer." },
      { title: "Kaydet ve paylaş", body: "Build'i bir isimle kaydet ya da kodunu (BCMA1.…) kopyalayıp arkadaşına gönder. Bir kodu açmak için çubuğa yapıştırman yeter. Resim, build'in sohbete yapıştırabileceğin bir görüntüsünü çıkarır." },
    ],
  },
  {
    key: "generator",
    title: "Build önerici",
    intro: "Senin için kurulan build'ler: popüler olan ya da maçına göre hazırlanan.",
    steps: [
      { title: "Popüler", body: "O heroyu oynayan en iyi oyuncular her aşamada ne alıyor, ne sıklıkla alıyor ve onunla ne kadar kazanıyor. Ana build, neredeyse hepsinin aldığı eşyalar." },
      {
        title: "Usta build",
        body: "Rakip takımı gir. Biliyorsan kendi takımını ve lane'inde kimlerin olduğunu da ekle. Uygulama build'i aşama aşama kurarken üç şeye bakar: en iyi oyuncular ne alıyor, eşya senin savaşına ne katıyor, rakip takıma ne cevap veriyor.",
      },
      {
        title: "Rol ve hasar",
        body: "Rolün carry, tempo, destek ya da ön saf olabilir. Otomatikte bırakırsan takımlara göre seçilir. Hasarın silah, büyü, karma ya da yakın dövüş olabilir. Otomatikte, en iyi oyuncular heroyu nasıl oynuyorsa öyle gider. Silah herosunda büyü seçersen yine de büyü build'i çıkar.",
      },
      {
        title: "Rakibe karşı eşyalar",
        body: "“Rakibe karşı” etiketi olan eşyalar rakip takım yüzünden orada: iyileşenlere karşı iyileşme azaltma, sersemletmelerine bir cevap, silahlarına karşı mermi direnci. Aşamalarının sonunda gelirler.",
      },
      {
        title: "Neden başka bir şey değil?",
        body: "Her aşamanın altında almadığın en iyi eşyaları ve nedenini görürsün: daha az oyuncu alıyordur, sana daha az katıyordur, rakibe daha zayıf bir cevaptır ya da çok pahalıdır.",
      },
      {
        title: "Canlı maçın",
        body: "-condebug açıksa Canlı maçımı yükle, maç başladıktan yaklaşık bir dakika sonra iki takımı da doldurur. Maçımı takip et, ekran açık kaldıkça bunu her maçta kendiliğinden yapar. Lobi listesinde herkesin rütbesini, o herodaki geçmişini ve kiminle girdiğini görürsün.",
      },
      {
        title: "Eşyalar nasıl ölçülüyor?",
        body: "Bir takım savaşında. Alana vuran bir yetenek, genelde vurduğu her düşman için ayrıca sayılır. Bu sayılar maç tekrarlarından gelir. Sersemletme de düşmanın karşılık veremediği süre kadar sayılır.",
      },
    ],
  },
  {
    key: "draft",
    title: "Hero seçimi",
    intro: "Seçim sürerken kimi alacağın.",
    steps: [
      { title: "Seçimleri gir", body: "Rakibin ve takımının seçimlerini geldikçe ekle, banları da. -condebug açıksa Canlı maçımı yükle bunları oyundan doldurur." },
      { title: "Rütbeleri seç", body: "Kazanma oranları, üstte seçtiğin rütbelerde son 30 günde oynanan bütün maçlardan gelir. Kendi maçların olmasa da çalışır." },
      { title: "Listeyi oku", body: "Herolar, rakip seçimlere karşı ve lane'inde ne kadar iyi gittiklerine göre sıralanır. Her satırda neyin sayıldığı ve arkasında kaç maç olduğu yazar." },
      { title: "Eklediğin herolarla uyum", body: "Tablo, eklediğin her heronun yanında (senin takımında) ya da karşısında (rakip takımda) diğer heroların nasıl gittiğini gösterir. Yeşil ve kırmızı, heroların kendi gücü çıkarıldıktan sonra kalan farktır." },
      { title: "Kendi sonuçların", body: "Steam hesap numaranı eklersen her herodaki kendi sonuçların da hesaba girer. Eklemesen de olur." },
      { title: "Sonra build", body: "Heronu buldun mu? Usta build'i buradan aç, iki takım da seninle gelir." },
    ],
  },
  {
    key: "live",
    title: "Canlı",
    intro: "Maçın başlar başlamaz kendiliğinden bulunur.",
    steps: [
      { title: "Tıklaman gerekmez", body: "-condebug açıksa uygulama maçın başladığını oyunun konsol kaydından görür ve bu ekranı açar." },
      { title: "Lobi", body: "İki takım, oyuncu oyuncu: hero, rütbe, o herodaki geçmişi, en çok oynadığı herolar, serileri ve kimlerin büyük ihtimalle birlikte girdiği. Maçın başında bir kez, maçın yayınından okunur. Valve maçı yayınlamıyorsa takımlar okunamaz." },
      { title: "Heron için not", body: "Oynadığın herodaki son maçların: kaçını kazandın, sürekli tekrar eden hatan ne (bu sefer dikkat edersin) ve eşyaların genelde ne zaman geliyor." },
      { title: "Lane'in", body: "Heron lane'indeki her rakibe karşı nasıl gidiyor, onlar en çok ne zaman güçlü ve onlara karşı ne alınıyor. Build'imi planla, Usta build'i iki takımla birlikte açar." },
    ],
  },
  {
    key: "heroes",
    title: "Hero sıralaması",
    intro: "Seçtiğin rütbelerde her hero ne durumda, son 30 günün maçlarına göre.",
    steps: [
      { title: "Rütbeleri seç", body: "Hero seçimi ekranındaki aralığın aynısı. Birinde değiştirirsen öbüründe de değişir." },
      { title: "Sıralama", body: "Her hero ortalama heroyla karşılaştırılır. S ve A belirgin şekilde daha çok, C ve D daha az kazanır. Az oynanan bir hero %50'ye doğru çekilir, yoksa birkaç şanslı maçla en üste çıkabilir." },
      { title: "Hero sayfası", body: "Bir heroya tıkla: sayıları, kime karşı güçlü, kime karşı zayıf olduğu, en iyi takım arkadaşları ve popüler build'i. Build'i oradan açabilirsin." },
      { title: "Eşyalar", body: "Eşyalar sekmesi dükkânı aynı rütbelerde sıralar, ister bütün herolar için ister biri için: kazanma oranı, ne kadar alındığı ve ne zaman alındığı. Her eşya kendi fiyatındakilerle karşılaştırılır, çünkü pahalıları zaten önde olanlar alır." },
      { title: "Herolarım ve Yama etkisi", body: "Herolarım, kendi sayılarını rütbendeki ortalama oyuncununkilerin yanına koyar. Yama etkisi, son yamadan sonra hangi hero ve eşyaların daha çok kazandığını ya da seçildiğini gösterir." },
    ],
  },
  {
    key: "mygame",
    title: "Oyunum",
    intro: "Kendi maçların senin hakkında ne söylüyor?",
    steps: [
      { title: "Hesabın", body: "Steam hesap numaranı bir kez yaz, ekran son 10 ya da 20 maçına baksın. Maçlar bu bilgisayarda kalır, bir dahaki sefere hızlı açılır." },
      { title: "Tek hero", body: "Solda bir hero seçersen dersler, zaman, ölümler ve eşyalar sadece o herodaki maçlarına bakar." },
      { title: "Kiminle kıyaslandığın", body: "En iyi oyuncular, kendi rütben, bir üst rütbe ya da istediğin başka bir rütbe. Senden biraz yukarıdakiler, önce kapatabileceğin farkları gösterir." },
      { title: "Dersler", body: "Birden fazla maçta sana puan kaybettiren hatalar, en sık olandan başlayarak. Azalıp azalmadıkları da yazar. Kendin görmek için o maçlardan birini aç." },
      { title: "Zaman", body: "Dakika dakika zamanın nereye gidiyor: hero savaşları, askerler ve yapılar, kamplar, yol, üs, bekleme ve ölü geçen süre. Alttaki satır kıyaslandığın oyuncular. En büyük farklar en başta." },
      { title: "Ölümler", body: "Bütün ölümlerin tek haritada, üssün altta: ne zaman, nerede ve nasıl. Neden ölüyorum? her birine bir düello gibi bakar." },
      { title: "Eşyalar", body: "En az iki kez oynadığın her hero için: her eşyayı genelde ne zaman aldığın, kıyaslandığın oyuncuların ne zaman aldığı ve çoğunun aldığı ama senin almadığın eşyalar. Bir eşya, önce başka bir şey aldığın için geç geldiyse bunu da söyler." },
      { title: "Herolar", body: "Rütbendeki ortalama oyuncuya göre hangi heroda daha iyi, hangisinde daha kötüsün ve neden. Bir de en iyi heroların gibi oynandığı için denemeye değer birkaç hero." },
      { title: "Gelişim", body: "Son altı ayda her heroda ruh, ölüm, KDA ve son vuruş. Yeni maçların eskilerden gerçekten daha iyi mi, onu da söyler." },
      { title: "Oturumlar", body: "Bir oturuşun ilk maçında ve beşincisinde, galibiyetten ve mağlubiyetten sonra, sabah ve gece nasıl oynuyorsun." },
    ],
  },
  {
    key: "match",
    title: "Maç analizi",
    intro: "Maçta ne oldu, bir dahakine neyi farklı yaparsın?",
    steps: [
      { title: "Maç aç", body: "Bir maç numarası ya da son maçların için Steam hesap numaranı yaz. Açtığın maç bu bilgisayarda kalır." },
      { title: "Maç biter bitmez", body: "Maçın bitince küçük bir kart nasıl geçtiğini, sana en çok ne puan kaybettirdiğini ve aynı şeyin önceki maçlarında da olup olmadığını gösterir. Ayarlar'dan kapatabilirsin." },
      { title: "Kısaca maç", body: "Önce hikâyesi: lane'ler, ruh farkı, maçın döndüğü an ve kimin taşıdığı. Sonra her oyuncu: build zamanlaması, girdiği ve kaçırdığı takım savaşları, harita oyunu, yapılar ve unvanlar." },
      {
        title: "Ölümler",
        body: "Her ölüm, nerede olduğu ve etrafta kimlerin olduğu. Yalnız yakalandı: takım savaşı dışındaydın ve yakında takım arkadaşın yoktu. Lane'de sayıca az: kendi lane'inde gank yedin, bu senin hatan değil.",
      },
      {
        title: "Neden öldün?",
        body: "Her ölüme bir düello gibi bakılır: o anki build'lerinizle, seni öldüren her şeyini dökerse sen ne kadar dayanırsın, sen dökersen o ne kadar dayanır. Listedeki eşyalar düelloyu çevirirdi ya da en çok değiştirirdi. Seni sadece bir saniye daha yaşatanlar listeye girmez.",
      },
      {
        title: "En iyi oyuncularla kıyas",
        body: "Her eşyayı ne zaman aldığın, heronun en iyi oyuncularının aldığı zamanın yanında: erken, zamanında, geç ya da çok geç. Çoğunun aldığı ama senin hiç almadığın eşyalar da orada. Birine cevap vermek için bir eşyayı öne aldıysan arkasındakiler gecikir. O gecikme sana yazılmaz.",
      },
      {
        title: "Tekrardan",
        body: "Valve tekrarı sakladıysa Tekrarı incele'ye bas. Her ölümden önceki son on saniyede yediğin her vuruşu (kim, neyle, ne kadar sağlığın kalmıştı) ve sana gelen her sersemletme, uyutma, susturma ya da tutmayı görürsün. Kendi yeteneklerin için de bir kullanımın kaç düşman yakaladığını ve genelde kaç yakaladığını. Önemli olan ne sıklıkla kullandığın değil, kullanınca ne yaptığın.",
      },
      { title: "Birçok maçta neden ölüyorsun", body: "Son maçlarının listesinden açılır: seni en çok kim öldürüyor, ne tür hasarla ve en sık hangi eşya işine yarardı." },
      { title: "Build'i aç", body: "Maç sonu build'ini Build kur'da aç, bir oyuncunun o maçtaki build'ini Build kur ekranına getirir." },
    ],
  },
  {
    key: "setup",
    title: "Kurulum",
    intro: "Uygulamanın bilgisayarından ve oyundan istedikleri.",
    steps: [
      {
        title: "-condebug",
        body: (
          <>
            Steam'de Deadlock'un Özellikler'ini aç, Başlatma Seçenekleri'ne <code>-condebug</code> ekle ve oyunu yeniden başlat. Oyun böylece bir konsol kaydı tutar.
            Uygulama oradan iki şey okur: hangi maçta olduğun ve hangi hesapla oynadığın. Canlı ekranı, Maçımı takip et ve maç paylaşımı buna ihtiyaç duyar.
          </>
        ),
      },
      {
        title: "Ayarlar",
        body: "Bir kez ayarladığın her şey Ayarlar ekranında ve bu bilgisayarda kalır: dil, Steam hesap numaran, uygulamanın görünüşü, Usta build'in rolü ve hasarı, arka planda çalışanlar. Kısa numara da olur, 7656 ile başlayan uzunu da. -condebug açıksa uygulama oyunda açık olan hesabı önerir. Başka birinin maçlarına bakmak için onun numarasını Maç analizi'ne yaz, seninki olduğu gibi kalır.",
      },
      {
        title: "Biten maçlarımı paylaş",
        body: "Ayarlar'da bulursun. Maçın bitince uygulama onu deadlock-api'den ister. Servis de maçı ve Valve'da varsa tekrarını saklar, böylece incelenebilir. Oyunda açtığın maçlar da Valve'ın onları sunduğu yerle birlikte iletilir. Sadece bu numaralar gönderilir. Durdurmak için işareti kaldır.",
      },
      { title: "Güncellemeler", body: "Uygulama kendini günceller ve yenilikleri söyler. Yama gelince sağ üstteki yuvarlak ok (Veriyi güncelle) en yeni heroları ve eşyaları indirir." },
    ],
  },
];

const TOPICS = LANG === "tr" ? TOPICS_TR : TOPICS_EN;

/** The guide: how to use each screen, opened on the first start and from the ? at the top right any time. */
export default function Guide({ open, topic, onClose, onTopic }: { open: boolean; topic: GuideTopic; onClose: () => void; onTopic: (t: GuideTopic) => void }) {
  if (!open) return null;
  // The Settings screen is explained under Setup.
  const shown = TOPICS.find((x) => x.key === (topic === "settings" ? "setup" : topic)) ?? TOPICS[0];
  return (
    <div className="overlay" onClick={onClose}>
      <div className="whats-new guide" role="dialog" aria-label={t("Guide")} onClick={(e) => e.stopPropagation()}>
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
                  <p>{s.body}</p>
                </li>
              ))}
            </ol>
          </section>
        </div>
      </div>
    </div>
  );
}

/** Whether the guide should open on its own: the first time the app starts. */
export function useFirstStart(open: () => void) {
  useEffect(() => {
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

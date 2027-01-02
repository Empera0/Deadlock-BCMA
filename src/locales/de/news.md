# Neuigkeiten

Was sich in jeder Version geändert hat, kurz und einfach.

## [0.17.1] – 2027-01-02

Die Suche oben findet jetzt alles in der App, und die 6v6-Listen zeigen nur noch Items, die du kaufen kannst.

### Geändert

1. **Die Suche findet alles.** Ctrl K kannte bisher nur Seiten und Helden. Jetzt findest du damit auch Items, Fähigkeiten, deine gespeicherten Builds, Tabs und Einstellungen. Wählst du ein Item, öffnet sich seine Karte auf der Seite „Items“. Wählst du eine Fähigkeit, siehst du ihre Werte bei ihrem Helden. Den Namen kannst du auf Deutsch oder auf Englisch eintippen.
2. **6v6 zeigt nur, was du kaufen kannst.** Legendäre Items wie „Geschenk der Ewigkeit“ gibt es in 6v6 nicht zu kaufen. Deshalb sind sie von der Seite „Items“, aus dem Shop im Build-Editor und aus den Vorschlägen verschwunden. In Street Brawl siehst du sie weiterhin, und auch in der Analyse eines alten Matches, in dem jemand eins hatte.

### Behoben

1. Auf der Seite „Items“ kam „Beitrag zum Sieg“ zu Stoßzeiten erst spät, und manchmal war es nur eine grobe Zahl. Die Zahlen für alle Spieler bringt die App jetzt selbst mit, also sind sie sofort da. Sie werden jeden Monat neu gemessen.
2. In den Einstellungen verschwand das Menü oben, wenn du nach unten gescrollt hast. Jetzt bleibt es da.
3. In hellen Designs waren die Icons der Fähigkeiten weiß auf weiß. Jetzt sind sie dunkel.

## [0.17.0] – 2027-01-02

Du siehst jetzt, was jedes Item wirklich bringt, in einem Match und in allen zusammen. Und der Build-Generator zählt jetzt auch Boni, die nicht immer wirken.

### Neu

1. **Items.** Diese neue Seite zeigt, was jedes Item in echten Matches bringt: wie oft es gekauft wird, wie es für die Käufer läuft und wie viel es heilt, austeilt, blockt und betäubt. Das siehst du für ein Match, pro Minute im Besitz, für seinen Preis und für alle Matches der letzten 30 Tage zusammen. „Heilende Kugel“ zum Beispiel heilt etwa 1.400 pro Match und 27 Milliarden im Monat. Du kannst dir alle Helden ansehen oder nur einen, in 6v6 und in Street Brawl.
2. **Items nebeneinander.** Klick bis zu vier Items an, um sie zu vergleichen. Der beste Wert in jeder Zeile ist markiert. Klick nur eins an, dann siehst du, welche Helden am meisten rausholen.
3. **Beitrag zum Sieg.** Teure Items kaufen Spieler, die sowieso schon vorne liegen. Die Siegquote lässt diese Items deshalb besser aussehen, als sie sind. Diese Zahl vergleicht jeden Kauf mit dem, was der Spieler in dem Moment sonst hätte kaufen können.

### Geändert

1. **Der Build-Generator zählt Boni mit Bedingung.** Manche Items helfen nur aus der Nähe, mit vielen LP oder ein paar Sekunden lang. Dieser Teil zählte bisher gar nicht. Jetzt zählt er für so viel vom Kampf, wie er in echten Matches wirkt, und beim Item steht, wie viel das ist. So bekommt Haze jetzt „Feuerstoß“ und Vindicta „Scharfschütze“. Die meisten ihrer Spieler kaufen sie sowieso. Der Build-Meister, die Powerkurve und der Berater im Build-Editor zählen genauso.
2. **Deadlock-Builds.** Der Knopf für Builds aus dem Spiel hieß bisher „Importieren“ und war leicht zu übersehen. Jetzt ist er ganz oben im Build-Editor. Wenn du einen Build über seine Nummer suchst, kannst du das # mittippen. Der Build-Name und „Speichern“ sind jetzt neben der Kaufreihenfolge.
3. **Die Item-Liste aus der Helden-Tierlist** ist jetzt auf der Seite „Items“.

### Behoben

1. Im Draft konnten Infernus, Seven, Vindicta und Lady Geist als siebter Platz stehen bleiben, nachdem du sie aus einem Team genommen hattest.
2. Die Feuerrate von „Vampirischer Kraftstoß“ und „Trance der Raserei“ wurde nicht mitgezählt. Jetzt schon.

## [0.16.0] – 2027-01-02

Du siehst jetzt, welche Helden dich killen, wie sich deine Siegchance im Match verschoben hat und wie dein ganzes Jahr lief.

### Neu

1. **Wer dich killt.** Im Tab „Kombo“ geht jeder Held in Minute 10, 20 und 30 voll auf deinen Build los, mit den Items, die er bis dahin meistens hat. Du siehst, wer dich in 6 Sekunden killt, was dich trifft und welches eine Item dich vor den meisten rettet.
2. **Siegchance.** Die Matchanalyse zeigt, wie wahrscheinlich der Sieg jedes Teams in jedem Moment war. Darunter stehen die Kills, Gebäude und Kämpfe, die das am meisten verschoben haben. Klick einen Moment an, dann siehst du ihn im Replay. Wir haben das an Matches geprüft, die sie noch nie gesehen hatte: Teams, denen sie 85 % gab, haben 85 % davon gewonnen.
3. **Was du gegen einen Helden kaufen solltest.** Die Heldenseite in der Helden-Tierlist nennt jetzt die Items, mit denen man gegen diesen Helden öfter gewinnt als mit anderen zum selben Preis, in 6v6 und in Street Brawl. Du siehst auch, wie viel öfter sie gegen ihn gekauft werden.
4. **Links zu einem Match.** „Teilen“ kopiert in der Matchanalyse einen Link. Wer ihn öffnet, sieht dieselbe Analyse im Browser, mit dem Spieler, den du gerade angeschaut hast. Du kannst den Link auch ins Feld „Match-ID“ einfügen.
5. **Ein ganzes Jahr.** „Jahr“, eine neue Seite in „Mein Spiel“, geht ein Jahr deiner Matches durch: was heraussticht, jeder Monat, die zweite Hälfte neben der ersten, alle deine Helden und wann du gewinnst. Ältere Jahre kannst du dir auch ansehen.

### Geändert

1. **Die Helden in „Beste Picks“ kannst du anklicken.** Im Draft kommt ein Held damit in das Team, das oben gewählt ist.
2. **Der Tab „Spieler“ ist nicht mehr leer.** In der Matchanalyse sind dort jetzt gleich alle Helden des Matches. Du musst vorher niemanden in der Übersicht auswählen.
3. **Items gegen einen Helden sind besser gemessen.** Der Build-Generator und die Live-Seite vergleichen ein Item jetzt mit anderen zum selben Preis. Vorher sah gegen einen starken Helden jedes Item schlecht aus, und ein paar glückliche Matches konnten ein schwaches Item gut aussehen lassen.
4. **„Fortschritt“ und „Sessions“ heben nur noch hervor, was sich mit Glück kaum erklären lässt.** Du siehst dort weniger Grün und Rot, aber darauf kannst du dich verlassen.
5. **„Wen sie killt“** nimmt die Helden jetzt aus 1.000 aktuellen Matches in hohen Rängen. Vorher waren es 300.

### Behoben

1. In der Kombo machten Apollos „Tadelloser Fechtstoß“ und Rat Kings „Schrottgranate“ ihren ganzen Schaden auf einen Schlag. Jetzt kommen die Treffer nacheinander, wie im Spiel.
2. Manchmal bleibt der Statistikdienst an einer Frage hängen, und dieser Teil der App zeigte dann stundenlang einen Fehler. Jetzt fragt die App ein bisschen anders und bekommt ihre Antwort.

## [0.15.1] – 2027-01-02

Die Windows-App bekommst du jetzt direkt auf der Webseite, und die App rechnet mit frischen Zahlen aus aktuellen Matches.

### Neu

1. **Download auf der Webseite.** Öffne https://empera0.github.io/Deadlock-BCMA/ auf einem Windows-PC, dann findest du oben rechts den Knopf „Download“. Ein Klick holt die neueste Version und zeigt dir, wie du sie installierst.

### Geändert

1. **Frische Zahlen aus aktuellen Matches.** Wie viel vom Schaden eines Helden aus der Waffe kommt, wie viel LP und Resistenz er in Minute 10, 20 und 30 meistens hat und wie viele Gegner jede Fähigkeit im Teamkampf trifft: Das alles ist neu gemessen, in 300 Matches aus hohen Rängen und 155 Replays. Die Build-Vorschläge, die Skill-Reihenfolge und „Wen sie killt“ rechnen damit.

## [0.15.0] – 2027-01-01

Deadlock BCMA läuft jetzt auch im Browser, sogar auf deinem Handy. Und es kennt Street Brawl.

### Neu

1. **Eine Version für den Browser.** Öffne https://empera0.github.io/Deadlock-BCMA/ auf dem Mac, unter Linux oder auf dem Handy. Du musst nichts installieren. Die Live-Seite und die Karte nach einem Match bleiben in der Windows-App, denn eine Webseite kann dein Spiel nicht sehen.
2. **Street Brawl.** In der Helden-Tierlist kannst du zwischen 6v6 und Street Brawl umschalten. Helden, Items, „Meine Helden“ und „Patch-Wirkung“ richten sich danach. Die Heldenseite sagt dir, welches der angebotenen Items du nehmen solltest und wohin deine Fähigkeitspunkte gehören. Im Match zeigt dir die Live-Seite dasselbe, und die Matchanalyse geht das Match Runde für Runde durch.
3. **Wen sie killt.** Der Tab „Kombo“ probiert deine Kombo an jedem Helden aus, in Minute 10, 20 und 30. Überlebt jemand, nennt er dir das billigste Item, das ihm den Rest gibt.
4. **Builds aus dem Spiel.** „Importieren“ zeigt dir die Builds, die es im Spiel für deinen Helden gibt: die meistgespielten oder die siegreichsten. Öffne einen und sieh nach, was seine Spieler wirklich kaufen, wann sie es kaufen und was du ändern solltest.
5. **Was du kaufen solltest.** Eine neue Seite in „Mein Spiel“ stellt deine Käufe auf einem Helden neben die der Topspieler oder der Spieler in deinem Rang. Sie sagt dir, was du weiter kaufen solltest, was du tauschen solltest und was einen Versuch wert ist.

### Geändert

1. **„Teilen“ kopiert jetzt einen Link.** Wer ihn öffnet, sieht deinen Build im Browser. Alte Build-Codes gehen mit „Importieren“ weiter auf.
2. Die App lädt die Spieldaten nicht mehr bei jedem Start neu. Das macht sie nur noch, wenn es eine neue Version des Spiels gibt oder eine Woche um ist.

### Behoben

1. Zu Street-Brawl-Matches gab es Lektionen über Lanes und Seelen, die dort keinen Sinn ergeben. Außerdem wartete die Live-Seite in einem Match mit acht Spielern auf zwölf.
2. Im Tab „Kombo“ waren zwei Spalten der Gegnerliste abgeschnitten, diese Helden konntest du nicht auswählen.
3. Im Shop des Gegners waren die Namen der Tiers schlecht zu lesen.

## [0.14.0] – 2026-12-31

Die App gibt es jetzt in acht Sprachen, und deine wählst du gleich im Setup.

### Neu

1. **Sechs neue Sprachen.** Zu Englisch und Türkisch kommen Deutsch, Spanisch, Französisch, brasilianisches Portugiesisch, Russisch und vereinfachtes Chinesisch. Die Seiten, die Lektionen, die Gründe hinter jedem Build und die Fähigkeitstexte: Alles ist in deiner Sprache.
2. **Das Setup fragt zuerst nach der Sprache.** Englisch ist vorausgewählt. Du kannst sie jederzeit in den Einstellungen ändern, dort steht „Sprache“ jetzt ganz oben. Wenn sich die App selbst aktualisiert, fragt sie nicht.
3. Die Helden-Tierlist kannst du jetzt auch nach Heilern filtern.

### Geändert

1. Die Namen von Helden, Items und Fähigkeiten gibt es in allen acht Sprachen, egal in welcher die App ist.
2. Die Suche findet Helden und Items auch unter ihrem englischen Namen. Statt ä, ö und ü kannst du a, o und u tippen.
3. In den Fähigkeitstexten steht, welche Maustaste du drückst (M1, M2 oder M3). Vorher fehlte das.
4. Wenn noch etwas anderes den Wert einer Fähigkeit ändert, sagt dir der Hinweis das in einfachen Worten. Vorher stand da ein interner Code.

### Behoben

1. Manche Balken waren nicht zu sehen: in der Matchanalyse die Schadensquellen eines Spielers und in „Mein Spiel“ deine Wertung im Schnitt auf jedem Helden.
2. „Sinner's Sacrifice“ stand in manchen Texten in Kleinbuchstaben.

# Nouveautés

Ce qui a changé dans chaque version, en court et en clair.

## [0.17.1] – 2027-01-02

La recherche en haut trouve maintenant tout ce qu'il y a dans l'appli, et les listes en 6v6 ne montrent plus que les objets que tu peux acheter.

### Changements

1. **La recherche trouve tout.** Avant, Ctrl K ne connaissait que les écrans et les héros. Maintenant, la recherche trouve aussi les objets, les capacités, tes builds enregistrés, les onglets et les paramètres. Choisis un objet et sa fiche s'ouvre sur la page « Objets ». Choisis une capacité et tu vois ses chiffres chez son héros. Tu peux taper le nom en français ou en anglais.
2. **En 6v6, seulement ce que tu peux acheter.** Les objets légendaires comme « Cadeau éternel » ne se vendent pas en 6v6. Ils ont donc disparu de la page « Objets », de la boutique de l'éditeur de build et des suggestions. Tu les vois toujours en Street Brawl, et dans l'analyse d'une ancienne partie où quelqu'un en avait un.

### Corrections

1. Sur la page « Objets », « Aide à gagner » mettait du temps à s'afficher aux heures de pointe, et ce n'était parfois qu'un chiffre approximatif. Les chiffres de tous les joueurs arrivent maintenant avec l'appli, donc ils sont là tout de suite. Ils sont mesurés à nouveau chaque mois.
2. Dans les paramètres, le menu du haut disparaissait quand tu descendais. Maintenant, il reste là.
3. Avec les thèmes clairs, les icônes des capacités étaient blanches sur fond blanc. Maintenant, elles sont foncées.

## [0.17.0] – 2027-01-02

Tu vois maintenant ce que chaque objet fait vraiment, dans une partie et dans toutes. Et le générateur de build compte aussi les bonus qui ne marchent pas tout le temps.

### Nouveautés

1. **Objets.** Cette nouvelle page montre ce que fait chaque objet dans de vraies parties : combien on l'achète, comment s'en sortent ses acheteurs, et combien il soigne, tape, bloque et étourdit. Tu le vois dans une partie, par minute où on l'a, pour son prix, et au total sur toutes les parties des 30 derniers jours. « Tir curatif », par exemple, soigne environ 1 400 PV dans une partie et 27 milliards en un mois. Regarde tous les héros ou un seul, en 6v6 et en Street Brawl.
2. **Objets côte à côte.** Clique sur quatre objets au maximum pour les comparer. Le meilleur de chaque chiffre est mis en avant. Clique sur un seul pour voir quels héros en profitent le plus.
3. **Aide à gagner.** Les objets chers sont achetés par des joueurs qui ont déjà de l'avance, donc leur taux de victoire les fait paraître meilleurs qu'ils ne sont. Ce chiffre compare chaque achat à ce que le joueur aurait pu acheter d'autre à ce moment-là.

### Changements

1. **Le générateur de build compte les bonus soumis à une condition.** Certains objets n'aident que de près, avec beaucoup de PV ou pendant quelques secondes. Avant, ces effets ne comptaient pas du tout. Maintenant, ils comptent pour la part du combat où ils sont actifs dans de vraies parties, et la note de l'objet te dit combien. Du coup, Nébula reçoit « Rafale » et Vindicta « Tir d'élite ». La plupart de leurs joueurs les achètent déjà. « Build sur mesure », la courbe de puissance et le conseiller de l'éditeur de build comptent pareil.
2. **Builds de Deadlock.** Le bouton qui ouvre les builds faits dans le jeu s'appelait « Importer », et on passait facilement à côté. Maintenant, il est tout en haut de l'éditeur de build. Si tu cherches un build par son numéro, tu peux aussi taper le #. Le nom du build et « Enregistrer » sont maintenant à côté de l'ordre d'achat.
3. **La liste des objets de la Tier list des héros** est maintenant sur la page « Objets ».

### Corrections

1. Dans le draft, Infernus, Seven, Vindicta et Dame Geist pouvaient rester sur le plateau comme une septième place après avoir été retirés d'une équipe.
2. La cadence de tir donnée par « Pulsion vampirique » et « Transe furieuse » n'était pas comptée. Maintenant, elle l'est.

## [0.16.0] – 2027-01-02

Tu vois maintenant quels héros te tuent, comment tes chances de victoire ont bougé pendant une partie et comment s'est passée toute ton année.

### Nouveautés

1. **Qui te tue.** Dans l'onglet Combo, chaque héros te fonce dessus aux minutes 10, 20 et 30, avec les objets qu'il a d'habitude à ce moment-là. Tu vois qui te tue en 6 secondes, ce qui te touche et l'objet qui te sauve de la plupart d'entre eux.
2. **Chances de victoire.** L'analyse de partie montre les chances de chaque équipe à chaque instant. En dessous, tu as les éliminations, bâtiments et combats qui les ont fait le plus bouger. Clique sur un moment pour le voir dans le replay. On l'a vérifié sur des parties qu'elle n'avait jamais vues : les équipes à qui elle donnait 85 % en ont gagné 85 %.
3. **Quoi acheter contre un héros.** Dans la Tier list des héros, la page d'un héros donne maintenant les objets avec lesquels on gagne plus souvent contre lui qu'avec d'autres au même prix, en 6v6 et en Street Brawl. Tu vois aussi combien de fois plus on les achète contre lui.
4. **Des liens vers une partie.** Dans l'analyse de partie, « Partager » copie un lien. Qui l'ouvre voit la même analyse dans son navigateur, sur le joueur que tu regardais. Tu peux aussi le coller dans le champ « ID de partie ».
5. **Une année entière.** « Année », une nouvelle page de Mon jeu, reprend un an de tes parties : ce qui ressort, chaque mois, la seconde moitié face à la première, tous tes héros et quand tu gagnes. Tu peux aussi regarder les années d'avant.

### Changements

1. **Tu peux cliquer sur les héros de « Meilleurs picks ».** Dans le draft, ça ajoute le héros à l'équipe choisie en haut.
2. **L'onglet « Joueur » n'est plus vide.** Dans l'analyse de partie, tous les héros de la partie y sont dès le début. Plus besoin d'en choisir un d'abord dans la vue d'ensemble.
3. **Les objets contre un héros sont mieux mesurés.** Le générateur de build et l'écran « En direct » comparent maintenant un objet aux autres du même prix. Avant, tous les objets avaient l'air mauvais contre un héros fort, et quelques parties chanceuses pouvaient faire passer un objet faible pour un bon.
4. **« Progrès » et « Sessions » ne signalent plus que ce que la chance explique mal.** Tu y verras moins de vert et de rouge, mais tu peux t'y fier.
5. **« Qui il tue »** prend maintenant ses héros dans 1 000 parties récentes de haut rang. Avant, c'était 300.

### Corrections

1. Dans Combo, l'Attaque en flèche d'Apollon et la Grenade de ferraille du Roi des rats faisaient tous leurs dégâts d'un seul coup. Maintenant, les coups arrivent l'un après l'autre, comme dans le jeu.
2. Parfois, le service de stats reste bloqué sur une question, et cette partie de l'appli affichait une erreur pendant des heures. Maintenant, l'appli pose la question un peu autrement et obtient sa réponse.

## [0.15.1] – 2027-01-02

Tu peux maintenant télécharger l'appli Windows directement sur le site, et l'appli calcule avec de nouveaux chiffres tirés de parties récentes.

### Nouveautés

1. **Le téléchargement sur le site.** Ouvre https://empera0.github.io/Deadlock-BCMA/ sur un PC Windows et tu verras le bouton « Télécharger » en haut à droite. Un clic récupère la dernière version et te montre comment l'installer.

### Changements

1. **De nouveaux chiffres tirés de parties récentes.** La part des dégâts de chaque héros qui vient de son arme, les PV et les résistances qu'il a d'habitude aux minutes 10, 20 et 30, et le nombre d'ennemis que chaque capacité touche en combat d'équipe. Tout a été mesuré à nouveau, sur 300 parties de haut rang et 155 replays. Les builds proposés, l'ordre des améliorations et « Qui il tue » s'appuient dessus.

## [0.15.0] – 2027-01-01

Deadlock BCMA s'ouvre maintenant dans ton navigateur, même sur ton téléphone, et il connaît Street Brawl.

### Nouveautés

1. **Une version pour le navigateur.** Ouvre https://empera0.github.io/Deadlock-BCMA/ sur un Mac, sous Linux ou sur ton téléphone. Il n'y a rien à installer. L'écran « En direct » et la petite carte de fin de partie restent dans l'appli Windows, parce qu'une page web ne peut pas voir ton jeu.
2. **Street Brawl.** Dans la Tier list des héros, tu peux passer du 6v6 à Street Brawl, et les héros, les objets, « Mes héros » et « Effet du patch » suivent. La page d'un héros te dit alors quel objet prendre parmi ceux qu'on te propose et où mettre tes points de capacité. Pendant la partie, l'écran « En direct » te montre la même chose, et l'analyse de partie la reprend manche par manche.
3. **Qui il tue.** L'onglet Combo essaie ton combo sur tous les héros aux minutes 10, 20 et 30. Si quelqu'un survit, il te donne l'objet le moins cher qui l'achève.
4. **Les builds faits dans le jeu.** « Importer » affiche les builds du jeu pour ton héros : les plus joués ou les plus gagnants. Ouvres-en un pour voir ce que ses joueurs achètent vraiment, quand ils l'achètent et ce qu'il faut changer.
5. **Quoi acheter.** Une nouvelle page de Mon jeu met ce que tu achètes sur un héros à côté de ce qu'achètent les meilleurs joueurs ou ceux de ton rang. Elle te dit quoi continuer d'acheter, quoi changer et quoi essayer.

### Changements

1. **« Partager » copie maintenant un lien.** Ceux qui l'ouvrent voient ton build dans leur navigateur. Les anciens codes de build s'ouvrent toujours avec « Importer ».
2. L'appli ne télécharge plus les données du jeu à chaque démarrage. Elle le fait seulement quand le jeu a une nouvelle version, ou au bout d'une semaine.

### Corrections

1. Les parties de Street Brawl recevaient des leçons sur les lanes et les âmes, qui n'y ont aucun sens. L'écran « En direct » attendait aussi douze joueurs dans une partie à huit.
2. Dans l'onglet Combo, deux colonnes de la liste des héros ennemis étaient coupées, et tu ne pouvais pas choisir ces héros.
3. Dans la boutique de l'ennemi, les noms des tiers étaient difficiles à lire.

## [0.14.0] – 2026-12-31

L'appli parle maintenant huit langues, et tu choisis la tienne à l'installation.

### Nouveautés

1. **Six nouvelles langues.** L'allemand, l'espagnol, le français, le portugais du Brésil, le russe et le chinois simplifié rejoignent l'anglais et le turc. Les écrans, les leçons, les raisons derrière chaque build et les textes des capacités : tout est dans ta langue.
2. **L'installation te demande d'abord ta langue.** L'anglais est choisi au départ. Tu peux en changer quand tu veux dans les paramètres, où « Langue » est maintenant tout en haut. Quand l'appli se met à jour toute seule, elle ne demande rien.
3. Dans la Tier list des héros, tu peux maintenant filtrer par soigneurs.

### Changements

1. Les noms des héros, des objets et des capacités peuvent être dans n'importe laquelle des huit langues, quelle que soit celle de l'appli.
2. La recherche trouve aussi un héros ou un objet par son nom anglais, et tu peux laisser tomber les accents.
3. Les textes des capacités disent sur quel bouton de la souris appuyer (M1, M2 ou M3). Avant, ça manquait.
4. Quand autre chose change aussi un chiffre d'une capacité, l'aide te le dit avec des mots simples. Avant, un code interne s'affichait.

### Corrections

1. Certaines barres étaient invisibles : d'où viennent les dégâts d'un joueur dans l'analyse de partie, et ton score moyen sur chaque héros dans Mon jeu.
2. « Sinner's Sacrifice » s'affichait en minuscules dans certains textes.

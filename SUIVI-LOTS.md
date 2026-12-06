# Suivi des lots

Les retours des testeurs (22/11/2026), répartis en lots. Ce fichier est mis à jour à chaque
changement : quand un élément démarre, est terminé, installé ou publié.

**Légende :** ✅ fait · 🔧 en cours · ⏳ à faire · ❓ question en attente · 🚀 publié

## Où on en est

| Lot | Thème | État | Version |
|---|---|---|---|
| 1 | Confort d'usage | 🚀 publié le 22/11/2026 | 0.7.6 |
| 2 | Apparence | 🚀 publié le 22/11/2026 | 0.8.0 |
| 3 | Organisation des réglages | 🚀 publié le 22/11/2026 | 0.9.0 |
| 4 | Bonus | 🚀 publié le 23/11/2026 | 0.10.0 |

Dernière version publiée : **0.23.0**.

## Lot 1 — Confort d'usage (0.7.6)

| Élément | État | Notes |
|---|---|---|
| Se souvenir du dernier onglet ouvert | ✅ | |
| Raccourci pour recharger Lagon | ✅ | Ctrl+Alt+R par défaut |
| Onglet « Raccourcis » : changer chaque raccourci, revenir aux réglages d'origine | ✅ | |
| Notifications de la barre fermée sans espace vide | ✅ | ajusté une 2ᵉ fois : la barre garde sa largeur, le texte est centré, elle ne grandit que si besoin |
| Statistiques affichées en permanence dans la barre fermée | ✅ | CPU, GPU, température, ping, followers |
| Enlever le nom dans la petite flèche de Windows | ✅ | le titre « Lagon » en haut du menu est retiré (la bulle au survol reste) |

Lot terminé et publié.

## Retouches hors lot (0.7.7)

| Élément | État | Notes |
|---|---|---|
| Notifications de la barre fermée affichées en entier, jamais coupées par « … » | 🚀 publié le 22/11/2026 | la barre s'élargit d'abord, puis passe sur plusieurs lignes ; les textes longs restent affichés plus longtemps |

## Lot 2 — Apparence

Aussi dans la 0.8.0 : les notifications Discord avec un nom long ne sont plus coupées par « … » (la barre s'élargit assez).

| Élément | État | Notes |
|---|---|---|
| Suivre le thème clair / sombre et la couleur d'accent de Windows | ✅ | Réglages › Apparence : thème Sombre / Clair / Comme Windows, couleur de la musique ou de Windows ; change tout seul quand tu changes Windows |
| Protection des écrans OLED (léger déplacement très lent des éléments blancs fixes) | ✅ | désactivée par défaut ; la barre fermée bouge d'1 pixel toutes les 90 s |
| Halos de couleur qui bougent lentement | ✅ | désactivés par défaut ; ne bougent que barre ouverte avec musique ou quand une musique joue |
| 4 styles pour le petit bonhomme | ✅ | Classique, Chat, Robot, Mignon (aperçus dans Réglages › Petit visage) |
| Nouveau logo | ✅ | le petit bonhomme (idée C) : icône de l'app, de la flèche Windows, de l'installateur et du site |

Lot terminé et publié.

## Lot 3 — Organisation des réglages

| Élément | État | Notes |
|---|---|---|
| Réglages façon osu! (grand panneau, liste qui défile à droite, catégories qui s'allument à gauche) | ✅ | la barre s'agrandit (720 × 420) quand tu ouvres les réglages, puis reprend sa taille |
| Moins de catégories, mieux regroupées | ✅ | 6 au lieu de 14 : Général, Apparence, Modules, Connexions, Pop-ups, Raccourcis |
| Ordre des widgets par glisser-déposer | ✅ | Réglages › Modules : attrape une ligne par ses petits points |
| Écran d'accueil au premier lancement pour choisir ses modules | ✅ | seulement pour une nouvelle installation ; « Revoir l'écran d'accueil » dans Réglages › Général |

Lot terminé et publié. Le site a aussi été adapté : sa démo a la place d'afficher le grand panneau des réglages.

## Lot 4 — Bonus

| Élément | État | Notes |
|---|---|---|
| Mini-jeu original à une touche, sans fin (activable / désactivable) | ✅ | « Saut de gravité » : onglet Jeu (manette), Espace ou clic pour passer du sol au plafond, record gardé ; à allumer dans Réglages › Modules |
| FPS en jeu | ✅ | Réglages › Modules › PC › Compteur de FPS ; mesurés par Windows (rien ne touche au jeu) ; un « Oui » Windows une seule fois puis fermer / rouvrir sa session ; tuile dans l'onglet PC ; bouton « FPS » dans Général › « Toujours afficher dans la barre fermée » (un clic allume tout, avec le bouton d'autorisation juste en dessous) |

Lot publié. La lecture des FPS marche chez toi depuis l'autorisation Windows.

## Retouches hors lot (0.10.1)

| Élément | État | Notes |
|---|---|---|
| « FPS » (et les autres stats) trop bas dans la barre fermée en mode Flottante | 🚀 publié le 23/11/2026 | décalées deux fois de 8 pixels ; maintenant alignées sur l'heure, collée ou flottante |
| Stats de la barre fermée recouvertes par la musique / les paroles (0.10.2) | 🚀 publié le 24/11/2026 | la place réservée aux stats était mesurée à 0 quand elles changeaient barre ouverte |

## Nouveautés hors lot (0.11.0)

| Élément | État | Notes |
|---|---|---|
| Mini-jeu « la Roue » (style roulette de casino) | 🚀 publié le 24/11/2026 | onglet Jeu › « Roue » en haut à gauche ; jetons pour de faux, mise 10 / 50 / ½ / Tout, Rouge ou Noir ×2, Vert ×14 ; à 0 jeton on repart avec 100 |
| Musique (Spotify…) plus affichée dans la barre depuis la 0.11.0 (0.11.1) | 🚀 publié le 24/11/2026 | bug introduit par la Roue, corrigé |
| Jeu de tarot | ⏳ idée | plus long à faire (78 cartes, règles) |

## Nouveautés hors lot (0.12.0)

| Élément | État | Notes |
|---|---|---|
| Notes rapides + calendrier | 🚀 publié le 26/11/2026 (0.12.1) |
| Minuteur de livraison (Uber Eats…) avec un petit vélo, plus petit et animé à l'arrivée (0.13.2) | 🚀 publié le 26/11/2026 | « livraison 25 min » ou « uber 20h40 » dans Notes (ou Ctrl+Alt+N en jeu) ; le vélo roule sous la barre fermée ; pop-up « Ta livraison est censée être arrivée » à l'heure ; +5 min si le livreur a du retard |
| La barre se refermait à chaque touche en écrivant une note (0.12.2) | 🚀 publié le 26/11/2026 (dans la 0.13.2) | Windows cache la souris pendant la frappe, Lagon croyait qu'un jeu l'avait prise |
| Ctrl+Alt+N cassait la barre (plus d'heure, plus de bonhomme, barre décalée) (0.12.1) | 🚀 publié le 26/11/2026 | le curseur placé dans le champ faisait défiler toute la barre | onglet Notes (calendrier) ; Ctrl+Alt+N en jeu : écrire, Entrée, retour au jeu ; « demain 20h », « vendredi », « le 12 », « 12/12 » placent la note dans le calendrier ; rappel en pop-up le jour même / à l'heure |

## Nouveautés hors lot (0.14.0)

| Élément | État | Notes |
|---|---|---|
| Titre de la musique trop long : il défile une fois au début du morceau (0.14.1) | 🚀 publié le 26/11/2026 (0.14.4) | seulement s'il ne rentre pas ; revient ensuite à « … » ; redéfile à chaque fois que la barre se referme (0.14.2) |
| La barre fermée se remplit de la couleur de la musique au fil du morceau (0.14.2) | 🚀 publié le 26/11/2026 (0.14.4) | se coupe dans Réglages › Modules › Musique |
| Rang d'ancienneté (idée : icônes « profil criminel » de GTA 6) | 🚀 publié le 26/11/2026 (0.14.4) | 7 badges dessinés pour Lagon : Inconnu, Repéré (1 jour), Fiché (1 semaine), Recherché (1 mois), Ennemi public (3 mois), Intouchable (6 mois), Légende (1 an) ; Réglages › Général › Ton rang ; badge à la place du petit visage (Apparence › Petit visage › Rang) ; petite animation propre à chaque badge ; pop-up à chaque nouveau rang |

## Nouveautés hors lot (0.15.0)

| Élément | État | Notes |
|---|---|---|
| Rang affiché en haut à gauche de la barre ouverte, plus d'option « Rang » pour le petit visage (0.17.2) | 🚀 publié le 27/11/2026 | un clic sur l'étoile ouvre Réglages › Général › Ton rang |
| Rang d'ancienneté = une étoile qui évolue (0.17.0) | 🚀 publié le 27/11/2026 (0.17.1) | Étoile naissante, Soleil (1 jour), Étoile blanche (1 semaine), Géante bleue (1 mois), Pulsar (3 mois, ex-Supergéante, logo différent de la Géante bleue en 0.17.1), Supernova (6 mois), Trou noir (1 an) ; style minimaliste avec anneau et étincelles |
| Logos des rangs dans un seul style (0.16.4) | 🚀 publié le 27/11/2026 (0.17.1) | lettre métallique comme le X : B gris pierre, X métal, MX violet, T doré, U bleu glacier, MAX rouge, S holographique |
| Rangs d'ancienneté façon raretés de cartes (0.16.2) | 🚀 publié le 27/11/2026 (0.17.1) | Basique (départ), X (1 jour), Méga X (1 semaine), Turbo (1 mois), Ultra (3 mois), MAX (6 mois), Secrète (1 an) ; nouveaux logos dessinés pour Lagon, chacun avec son animation |
| Logo d'OBS sur l'onglet OBS (0.16.1) | 🚀 publié le 27/11/2026 (0.17.1) | à la place de la petite caméra |
| Module « Clips » (0.16.0) | 🚀 publié le 27/11/2026 (0.17.1) | à allumer dans Réglages › Modules ; dernier clip NVIDIA (jeu, heure, taille, Regarder, Dossier) + toutes les options du clip à la voix |
| Vérifier que le clip est bien enregistré + dernier clip (0.15.2) | 🚀 publié le 27/11/2026 (0.17.1) | pop-up « Clip enregistré » seulement quand le fichier NVIDIA existe vraiment, sinon « Le clip n'a pas été enregistré » ; Réglages › Raccourcis › Clip à la voix : dernier clip (jeu, heure, taille) avec Regarder et Dossier |
| Nouvelle phrase pour le clip à la voix : « Lagoune clip moi ça » (0.18.1) | 🚀 publié le 27/11/2026 (0.18.1) | que des mots français pour le moteur français : 92 % au test, les phrases qui ressemblent restent sous 60 % |
| « Lagon clip that » : clip à la voix avec NVIDIA | 🚀 publié le 27/11/2026 (0.17.1) | Réglages › Raccourcis › Clip à la voix ; écoute hors ligne ; appuie sur ton raccourci NVIDIA (Alt + Z) comme un Stream Deck ; éteint par défaut |

## Nouveautés hors lot (0.18.0)

| Élément | État | Notes |
|---|---|---|
| Titre de la musique trop long : il défile en boucle tant qu'il n'y a pas de paroles (0.18.0) | 🚀 publié le 27/11/2026 | retour d'un testeur ; plus de « … » sur le titre : pause au début, défilement doux, recommence sans fin tant que la musique joue ; s'arrête en pause, barre ouverte, pop-up ou plein écran ; les paroles restent comme avant (défilement des paroles et barre élargie essayés puis retirés) |

## Nouveautés hors lot (0.19.0)

| Élément | État | Notes |
|---|---|---|
| Assistant vocal « Lagoune t'es là ? » (mini Jarvis) | 🚀 publié le 27/11/2026 (0.19.2) | ton idée ; Réglages › Raccourcis › Assistant vocal (éteint par défaut). Petit son mignon + petit visage au centre avec un « ? », puis 6 s pour dire : mets / coupe la musique, musique suivante / précédente, monte / baisse le son, clip moi ça, laisse tomber. Aussi d'un coup : « Lagoune coupe la musique ». Hors ligne, sur ton PC. « Hé Lagoune » écarté : il partait sur « eh la gonzesse » |
| L'assistant arrêtait d'écouter au bout d'un moment (0.19.1) | 🚀 publié le 27/11/2026 (0.19.2) | le moteur de Windows se coupait sans rien dire quand le micro changeait ou se reconnectait ; maintenant Lagon le relance tout seul (vérifié toutes les 3 s). Réglages › Assistant vocal montre la dernière phrase entendue et son score, et quand l'écoute a été relancée ; « Lagoune t'es là » un peu moins exigeant (78 % au lieu de 82 %) |
| Onglet PC : un ami ne voyait pas toutes les cases (0.19.2) | 🚀 publié le 27/11/2026 | retour d'un testeur. Quand le compteur de FPS est éteint (réglage de base), la case FPS vide restait affichée et poussait la case Ping hors de la carte ; chez toi le compteur est allumé, donc tout tenait. Corrigé, et l'onglet défile si un jour les cases ne tiennent pas. En plus : Lagon garde sa taille si la « Taille du texte » de Windows est agrandie (avant, la carte et les Réglages débordaient) |

## Nouveautés hors lot (0.20.0)

| Élément | État | Notes |
|---|---|---|
| Plus aucune commande vocale (0.20.0) | 🚀 publié le 29/11/2026 | ta demande : « Lagoune t'es là ? », « Lagoune clip moi ça » et tout l'assistant vocal sont retirés (Lagon n'écoute plus le micro du tout). L'onglet Clips reste : dernier clip NVIDIA, Regarder, Dossier, bouton « Tester le clip » |
| Ton nom retiré des fichiers (0.20.0) | 🚀 publié le 29/11/2026 | plus aucune trace de ton nom de famille dans le code, la doc ni le programme compilé (avant, le Lagon.exe publié contenait ton nom d'utilisateur Windows dans des chemins internes) |

## Nouveautés hors lot (0.21.0)

| Élément | État | Notes |
|---|---|---|
| Onglet « Gages » : roues de gages avec tes potes (0.21.0) | 🚀 publié le 05/12/2026 (serveur des rooms en ligne le même jour) | ton idée et celle de ton pote. Quelqu'un crée une room (code de 6 lettres), les autres le tapent dans leur Lagon. L'hôte fait tourner deux roues (condition + gage), garde jusqu'à 4 règles, **les mêmes pour tout le monde**. Pendant la game, n'importe qui fait +1 à n'importe qui ; pop-up « Gage : 5 pompes » sur la barre de celui qui prend. Fin de la partie : récap de qui doit combien (les pompes s'additionnent). Règles « auto » (mourir en premier, plus de morts que de kills, moins de 10 kills, perdre la game) comptées toutes seules après le match avec la clé Valorant de chacun. L'hôte peut ajouter ses propres cases. Tes potes l'ont avec la mise à jour automatique |

## Nouveautés hors lot (0.22.0)

| Élément | État | Notes |
|---|---|---|
| Un tip pour la game suivante (0.22.0) | 🚀 publié le 05/12/2026 | ta demande : après chaque match classé, Lagon lit tes stats et te donne **un seul** conseil, le plus important (« Monte ton crosshair à hauteur de tête », « Arrête de mourir en premier, joue le trade », « Attends ton util avant d'entrer » pour un duelliste, « Joue plus slow, choisis tes duels », « Joue plus agressif, prends de l'espace », « Reste sur ta cible jusqu'au kill », « Utilise tes compétences avant de peek », « Grosse game, garde ce rythme »…), avec la stat qui l'explique. Pop-up une fois quand le match arrive + ligne sous le dernier match dans l'onglet Valorant. Seuils réglés pour ton niveau. Réglages › Comptes › Valorant pour le couper |
| Rang des joueurs de la game en cours | ⏸️ mis de côté | impossible proprement pendant la game ; après la game ce serait possible, tu as préféré le laisser de côté |

## Nouveautés hors lot (0.23.0)

| Élément | État | Notes |
|---|---|---|
| Bouton « Écran étiré » (0.23.0) | 🚀 publié le 06/12/2026 | ta demande : une tuile « Écran » dans l'onglet PC passe ton écran principal en 1280×960 (mêmes Hz, 240) en un clic, et « Revenir » le remet en normal. Raccourci Ctrl+Alt+S, même en jeu. Résolution au choix dans Réglages › Modules › PC (1280×960, 1440×1080, 1280×1024, 1024×768). Revient tout seul en normal au redémarrage du PC |

| Résolution étirée choisie selon ton écran (0.23.1) | 📦 installé sur ton PC, pas publié | ta demande : dans Réglages › Modules › PC, la liste vient maintenant de l'écran de chacun (seulement les résolutions qu'il accepte : 4:3, 5:4, 16:10… en premier, les autres derrière « Autres »). Si la résolution choisie n'existe pas sur l'écran, la tuile prend la plus proche. Une résolution perso se crée d'abord dans le panneau NVIDIA / AMD, puis elle apparaît dans la liste |

## Autres idées proposées (pas encore dans un lot)

Alertes Twitch (follow / sub / raid), bouton clip, marqueur de stream, démarrer / arrêter OBS et
replay buffer, 5 dernières parties Valorant, objectif du jour, stats de session, couper le micro
Windows, minuteur / Pomodoro, météo, bilan hebdo du temps d'écran.

Suivi des rendus de montage (26/11/2026) : ⏸️ mis de côté (trop compliqué à mettre en place). Testé chez toi : After Effects ne montre rien de l'extérieur pendant un rendu (barre invisible pour Windows, titre fixe, vidéo et journal écrits seulement à la fin). Restent possibles : un rendu lancé par Lagon avec l'outil aerender (vrai %), ou juste une pop-up « rendu terminé ». DaVinci Resolve : vrai % et temps restant possibles seulement avec la version Studio (option « External scripting » sur Local + Python). Vegas Pro : peut-être, à tester. CapCut : probablement pas.

Suivi de commande Uber Eats (26/11/2026) : pas d'accès officiel pour les clients (seulement pour les restaurants et les entreprises), remplacé par le minuteur de livraison ci-dessous.

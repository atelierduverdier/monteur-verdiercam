# Mode d'emploi du Monteur VerdierCAM

Le Monteur VerdierCAM filme VerdierCAM pendant que tu t'en sers, puis prépare tout seul le montage d'après tes
gestes : il zoome sur ce que tu cliques, écrit le nom des réglages que tu touches, coupe les temps morts et
sous-titre ta voix. Tu relis, tu corriges, tu écris la vignette et tu rends la vidéo, prête pour YouTube.

Il est gratuit et libre (licence GPL). Il marche sous Windows 10 et 11, et sous Linux.

## Installer

**Windows** : déballe le zip où tu veux, puis double-clique sur « Monteur VerdierCAM.exe ». Le dossier se déplace
en entier : tout ce qu'il contient sert au Monteur (ffmpeg pour l'image et le son, whisper pour les sous-titres).
Au premier lancement, Windows peut afficher « Windows a protégé votre ordinateur » : « Informations
complémentaires », puis « Exécuter quand même ».

**Linux** : rends le fichier exécutable, puis lance-le :

```bash
chmod +x Monteur-VerdierCAM-*-linux-x86_64.AppImage
./Monteur-VerdierCAM-*-linux-x86_64.AppImage
```

Il marche sur toute distribution de 2022 ou après (Ubuntu 22.04, Debian 12, Mint 21…). Pour filmer, il lui faut
**gpu-screen-recorder** (paquet de ta distribution, ou Flatpak) : il passe par le dialogue de ton bureau pour
choisir la fenêtre, le même qu'OBS.

## Au premier lancement

La boîte **Ce qu'il faut** dit ce que le Monteur a trouvé : de quoi lire et rendre les vidéos, filmer, sous-titrer,
et où est VerdierCAM. Ce qui manque y a son bouton :

- **Modèle des sous-titres** : « Télécharger… » apporte le modèle de Whisper (575 Mo, une seule fois). Les
  sous-titres se font ensuite sur ton ordinateur, rien n'est envoyé nulle part. L'avancement s'affiche en bas de la
  fenêtre et dans cette boîte. Si tu fermes le Monteur pendant le téléchargement, il te le demande d'abord ; arrêté, le
  téléchargement reprendra où il en était la fois suivante.
- **VerdierCAM** : s'il n'est pas trouvé tout seul, « Choisir… » et montre-lui le programme.

On la rouvre par Aide › Ce qu'il faut.

Un seul Monteur s'ouvre à la fois. Le relancer alors qu'il l'est déjà, sur un autre bureau virtuel ou réduit, fait
venir sa fenêtre ; si le bureau ne le permet pas, une notification (une boîte sous Windows) dit qu'il est déjà ouvert.

## Filmer

Le bouton **Filmer** du ruban filme VerdierCAM. La ligne à côté dit ce qu'il va faire : « VerdierCAM ouvert : son
écran entier, gestes notés », « VerdierCAM lancé et filmé : sa fenêtre seule », et avec deux écrans « la vidéo suivra
ta souris ».

Juste à côté du bouton (sous Linux), choisis ce qui est filmé : **Fenêtre seule** ou **Écran entier**. En fenêtre
seule, on ne voit que VerdierCAM : un bloc-notes posé par-dessus pour lire ton texte n'est pas dans la vidéo. La toute
première fois, KDE te demande quelle fenêtre filmer, puis la reprend : choisis « VerdierCAM », pas « Monteur
VerdierCAM », qui est la fenêtre du Monteur. Si c'est elle qui a été gardée, le Monteur s'en aperçoit au clic suivant,
l'oublie et te fait choisir de nouveau. Avec **plusieurs VerdierCAM ouverts**, la boîte de KDE se rouvre à chaque prise,
et le Monteur te dit avant laquelle choisir, par le titre de sa fenêtre : celui où tu viens de travailler. Si deux
fenêtres portent le même titre, la boîte ne les distingue pas : ouvre ou enregistre ton document dans le bon VerdierCAM
(sa fenêtre prend alors le nom du fichier : « VerdierCAM — porte.vcam »), ou choisis l'écran entier.

**Une prise figée se voit pendant la prise** : dans la première minute, le Monteur regarde l'image filmée. Si elle ne
bouge pas alors que tu travailles dans VerdierCAM, une notification muette te le dit dans les dix premières
secondes : arrête la prise et refais Filmer, la boîte de KDE redemandera la fenêtre. En écran entier, tout ce qui passe sur l'écran
se voit, le navigateur compris. Dans les deux cas, tes gestes sont notés et les zooms se préparent. Le choix est
gardé pour les prises suivantes ; au départ, c'est l'écran entier.

- VerdierCAM **pas ouvert** : le Monteur le lance et filme sa fenêtre. VerdierCAM note alors chacun de tes gestes
  (clics, réglages, boîtes ouvertes) : c'est d'eux que naissent les zooms et les étiquettes.
- VerdierCAM **déjà ouvert** : il n'est pas relancé et ton travail reste là. Sa fenêtre est filmée telle quelle, et
  le Monteur lui demande de noter tes gestes à partir de là. « Gestes notés ✓ » le confirme en quelques secondes. Un
  VerdierCAM plus ancien ne sait pas répondre : une notification te le dit. Pour avoir tes gestes, il faut alors le
  fermer et cliquer de nouveau sur Filmer.

En **écran entier**, sous Linux, c'est l'écran où est VerdierCAM qui est filmé, sans rien demander. Si tu passes un moment sur
le navigateur (pour montrer une retouche de photo, par exemple), on le voit dans la vidéo. Pendant la prise, KDE dit au
Monteur, toutes les demi-secondes, où sont la fenêtre de VerdierCAM et ta souris. Les zooms tombent donc juste même
si la fenêtre n'est pas agrandie ou si tu la déplaces. Sur le navigateur, il n'y a pas de geste noté, donc pas de
zoom : on voit l'écran entier. Ces relevés sont gardés avec la prise (`place <prise>.jsonl`, sous `Monteur/` dans son dossier). Les notifications
se voient aussi : mets « Ne pas déranger » pendant la prise. Le dialogue de KDE ne revient que si KDE ne répond pas,
et seulement la toute première fois : c'est alors la fenêtre seule qui est filmée, comme avant. Sous Windows, c'est
toujours la fenêtre.

Pour filmer **autre chose** (une autre fenêtre, ou tout l'écran pour en montrer plusieurs) : Fichier › **Filmer une
autre fenêtre ou tout l'écran…**. Le choix s'ouvre à chaque fois : sous Linux, le dialogue de KDE (l'écran, une
zone ou une fenêtre) ; sous Windows, la boîte « Que filmer ? », les écrans en tête, celui ou celle filmé la dernière
fois déjà choisi : Entrée pour le reprendre. Les gestes de VerdierCAM ne sont alors pas notés.

**Deux écrans** (sous Linux, en écran entier) : quand plusieurs écrans sont branchés, Filmer les filme tous, sans
demander. En fenêtre seule, seule la fenêtre de VerdierCAM est filmée, quel que soit le nombre d'écrans. Par exemple, la 3D à côté de VerdierCAM sur le deuxième écran. À l'arrêt, le Monteur en fait une seule
vidéo qui montre en entier **l'écran où est ta souris**, même quand elle sort de VerdierCAM (le navigateur sur
l'autre écran) : KDE la suit pendant la prise. Un passage de moins de 2 secondes sur l'autre écran ne
fait pas changer l'image. Sans KDE, ce sont les gestes de VerdierCAM qui disent où est la souris. S'il ne les note pas non plus, c'est l'écran où
l'image bouge le plus qui est montré. Pour voir les deux à la fois, coche Fichier › **Deux écrans : l'autre en médaillon** avant d'arrêter la prise.
L'écran de ta souris reste en entier, et l'autre se pose en bas, au quart de la largeur, du côté où ta souris n'est
pas. Le choix est gardé pour les prises suivantes. Les vidéos de chaque écran sont gardées dans le dossier `écrans`, à côté de la prise. Coller les écrans
réencode la vidéo : sur une longue prise, l'attente dure quelques minutes avant que la prise arrive.

Et dans le menu Fichier, **Enregistrement simple** : une vidéo vite faite, sans décompte ni préparation, toujours
dans Copies d'écran.

Trois bips annoncent la première image : ils ne sont pas filmés. Pendant la prise, le vu-mètre montre ton micro
(« Micro muet ? » s'il ne reçoit rien). Pour arrêter : le bouton **Arrêter**, ou **Windows+F12** (Meta+F12 sous
Linux) depuis n'importe quelle fenêtre. Le son de l'ordinateur et ta voix sont enregistrés, ta voix des deux côtés
même si ton micro n'en donne qu'un.

La prise arrive dans la liste, s'ouvre, et **Préparer le montage** se lance tout seul.

## La webcam

Pour te montrer dans la vidéo : coche **Fichier › Filmer aussi la webcam** (s'il y a plusieurs caméras, **Quelle
webcam** choisit la bonne). Elle est alors filmée avec chaque prise (pas avec l'enregistrement simple) : « ● webcam »
s'allume à côté du vu-mètre. Elle s'enregistre à part, à côté de la prise (`… webcam.mkv`), et s'incruste au
montage, calée toute seule :

- **La vignette**, en bas à droite au départ. Dans la visionneuse, à l'arrêt : glisse-la pour la déplacer, tire son
  coin bas droit pour la retailler. L'inspecteur (rien de choisi dans la ligne de temps) la montre ou la cache, règle
  sa taille, la pose dans un coin, et retouche son calage.
- **En grand**, pour parler aux gens en cachant ton travail : **W** à la tête de lecture la fait grandir jusqu'à
  toute l'image pour 5 s ; **W** encore la ramène en vignette. Les passages se voient dans la piste **Webcam** de la
  ligne de temps : ils s'y glissent, s'allongent, et un glisser dans la piste en crée un. Tes sous-titres restent
  par-dessus.
- **En grand dès le tournage** : pendant la prise, **Meta+F11** (Windows+F11 sous Windows), le bouton S de la voie 5
  du nanoKONTROL2 ou un clic sur « ● webcam » la passent en grand, puis la ramènent. « ● webcam en grand » s'allume
  en orange, et la prise arrive avec ces passages déjà posés, à retoucher comme les autres. KDE fait confirmer
  Meta+F11 la première fois, comme Meta+F12. Une notification sans son (« Webcam en grand », « Webcam en vignette »)
  confirme chaque appui, puisque le Monteur est souvent caché pendant qu'on filme ; elle ne se voit pas dans une
  prise d'une seule fenêtre. Meta+F11 pressée hors d'une prise avec webcam le dit aussi.

Ce que tu vois est ce qui sort : le rendu incruste la webcam comme la visionneuse.

Sous Windows, une caméra branchée peut rester invisible si Windows en interdit l'accès : le micro de la caméra
marche, l'image non. Le Monteur le dit, dans **Aide › Ce qu'il faut** (ligne « Webcam ») et quand la webcam n'a rien
filmé, avec l'interrupteur à activer dans **Paramètres › Confidentialité et sécurité › Caméra**. Relance ensuite le
Monteur.

## Les prises et les projets

À gauche, la liste des prises du dossier : miniature, date, durée, et leur état (montée, vignette, envoyée). Un
clic ouvre une prise ; clic droit : la mettre à la corbeille (jamais de suppression définitive).

Pour en jeter **plusieurs d'un coup**, choisis-les comme dans un gestionnaire de fichiers : **Ctrl+clic** en ajoute
une (ou la retire), **Maj+clic** prend toutes celles entre la dernière cliquée et celle-ci (Ctrl+Maj+clic les
ajoute au choix). Ces clics n'ouvrent pas de prise. « N prises choisies » s'affiche au-dessus de la liste, avec
**Corbeille…** et **Aucune** (tout désélectionner) ; un clic droit sur l'une d'elles, ou Fichier › Mettre les N
prises choisies à la corbeille, fait la même chose. Une seule confirmation dit combien partent, lesquelles, avec
leurs fichiers et leur poids. Si la prise ouverte en fait partie, elle est d'abord enregistrée, puis fermée.
Un clic simple revient à une seule prise.

Les prises arrivent dans **Copies d'écran** (voir « Où sont les fichiers »). **Une vidéo, un dossier** : au premier
« Préparer le montage », une prise neuve part d'elle-même dans un dossier à elle, dans **Montages**, avec tout ce qui
l'accompagne. Le dossier porte la date de la prise (« 2026-12-09 14-40 »). Une fois le titre écrit (celui de la
description, sinon celui de la vignette), le Monteur propose une fois de le renommer : « 2026-12-09 Gnome recto
verso ». Il le propose à la prochaine ouverture de la prise, ou au prochain Ctrl+S. **Fichier › Remettre dans Copies
d'écran** défait le rangement : chaque fichier revient à côté de la prise, et le dossier vide s'en va.

Dans le dossier, la prise, sa webcam et son `.monteur` sont en tête. Le reste a sa place :

- `YouTube/` : ce qui part sur YouTube (le rendu, la vidéo avec vignette, la vignette en PNG et en JPG, la
  description avec ses chapitres, les sous-titres `.srt`) ;
- `Réels/` : les réels, le court vertical, l'extrait GIF ;
- `Brouillons/` : les rendus Brouillon ;
- `Monteur/` : ce que le Monteur garde pour lui (le montage, les journaux de VerdierCAM, les relevés de KWin) ;
- `Vidéos importées/` et `écrans/`, comme avant.

Le journal des gestes de VerdierCAM est copié dans `Monteur/gestes/` à la préparation : le dossier tient tout seul,
on peut le déplacer ou le sauvegarder. Les vidéos déjà faites ne bougent jamais d'elles-mêmes. Pour en ranger une,
ouvre-la, puis **Fichier › Ranger cette vidéo dans son dossier…** : une confirmation dit chaque fichier et sa place,
et rien ne bouge sans ton oui. Rien n'est jamais écrasé ni effacé. Un projet d'avant reste à plat, et s'ouvre comme
avant. Le Monteur 1 ne retrouve pas les fichiers d'un projet rangé.

Fichier › Nouveau projet crée aussi un dossier rangé, sous le nom que tu tapes. Le sélecteur en haut de la liste passe
d'un dossier à l'autre ; « Ouvrir le dossier » le montre.

## Préparer le montage

Montage › Préparer le montage (ou le gros bouton orange) lit la prise et le journal des gestes de VerdierCAM :

- un **zoom** sur chaque endroit où tu travailles, une **étiquette** au nom de chaque réglage touché ;
- les **temps morts** (silence et image immobile) coupés. Sans journal des gestes, le Monteur ne sait pas si tu agis
  en silence. Il coupe donc d'office seulement ce que l'image rend sûr : un silence d'au moins 4 s où rien ne bouge à
  l'écran, ou un passage où l'image bouge seule (la machine qui tourne), qu'il accélère. Le reste est seulement
  proposé : « Couper les temps morts », dans l'inspecteur quand rien n'est choisi, les coupe tous d'un coup ;
- les **sous-titres** de ta voix (Montage › Langue des sous-titres pour une autre langue que le français) ;
- avec le journal des gestes, un **chapitre** par atelier visité (Croquis, Usinage, Relief…). Les chapitres que tu as
  écrits restent. Un chapitre de moins de 10 s se fond dans son voisin, parce que YouTube le refuserait.

Tout est à relire : rien n'est figé, chaque élément se change dans la ligne de temps.

## Monter

- **La visionneuse** montre l'image montée de l'instant, zooms et étiquettes compris. Un zoom choisi : son cadre
  orange se glisse, se retaille par un coin ; tracer à côté en fait un autre.
- **La ligne de temps** : chapitres, vidéos, zooms, étiquettes, clics, sous-titres, voix, coupes. Un clic dans la
  règle place la tête ; un élément se glisse, s'allonge par un bord ; double-clic dans une piste vide : un élément de
  2 s. Molette : défiler ; Ctrl+molette : resserrer.
- **L'inspecteur** règle l'élément choisi (début, fin, grossissement, texte…), sinon le montage entier : montrer les
  zooms (décochée, l'image reste entière ; les zooms restent sur leur piste, prêts à revenir), les clics, les étiquettes, les sous-titres (incrustés dans l'image, ou à part en .srt), le fondu aux coupes, le carton
  « Réalisé avec VerdierCAM » à la fin.
- **Une musique douce** : dans l'inspecteur, quand rien n'est choisi, « Musique : choisir un fichier… » (un fichier à
  toi : rien n'est fourni). Au rendu, elle joue doucement sous toute la vidéo, en boucle s'il le faut, et baisse
  d'elle-même d'environ 18 dB dès que tu parles, pour remonter en une seconde après la phrase. Elle ne passe pas sous
  le carton de fin. Le fichier est retenu par rapport au dossier de la prise : range-le à côté d'elle.
- **Le panneau Texte** montre tout ce que tu dis : un clic va à la phrase, « Couper » la retire du montage.
- **Les vidéos insérées** (Intercaler, Par-dessus) : une autre vidéo qui coupe la prise, ou qui passe par-dessus
  pendant que ta voix continue.
- **Relire vite** : le bouton **×2**, à côté de Lire, relit la prise deux fois plus vite, la voix à la même hauteur
  (pas de voix de souris). Ce qui te gêne en relisant, marque-le d'un **R** sans t'arrêter : un fanion rouge se pose
  dans la règle. **Tab** saute ensuite de marque en marque (Maj+Tab, à l'envers), pour y revenir une fois la relecture
  finie. R au même endroit retire la marque. Les marques sont gardées avec le montage ; elles ne vont pas dans la
  vidéo.

Les touches :

| Touche | Geste |
|---|---|
| Espace | lire, mettre en pause |
| K | arrêter (revient d'où la lecture est partie) |
| J, L | 5 s en arrière, en avant |
| ←, → | une image (Maj : une seconde) |
| Début, Fin | début, fin de la prise |
| C, puis C | une coupe, de la première à la seconde fois (ou clic droit, ou Entrée) |
| Z | un zoom à la tête |
| S | couper en deux l'élément choisi |
| M | un chapitre |
| R | une marque « à revoir » à la tête (au même endroit : la retire) |
| Tab, Maj+Tab | la marque suivante, la précédente |
| W | la webcam en grand à la tête, ou de retour en vignette |
| Suppr, Échap | supprimer, désélectionner |
| Ctrl+Z, Ctrl+Maj+Z | annuler, rétablir |
| Ctrl+S | enregistrer le projet : la première fois, tu choisis son dossier et son nom (le titre de la vidéo est proposé), ensuite il s'écrit au même endroit ; le montage s'enregistre aussi tout seul |
| Ctrl+Maj+S | enregistrer le projet sous un autre nom, ou ailleurs |

## Nettoyer la voix

Le bouton **Voix** : bruit de fond, coupe du grave, sifflantes, compresseur, puis niveau égal (comme YouTube
l'attend). « Écouter avant » et « Écouter après » font entendre dix secondes autour de la tête. Les réglages valent
pour toutes les prises.

Le bruit de fond (ventilation, ronflement de l'atelier, souffle) est retiré par **DeepFilterNet**, un petit réseau
qui reconnaît la voix : entre les phrases, le bruit disparaît. Il est dans le Monteur, rien à télécharger, et
travaille sur le processeur : un peu plus d'une minute pour 40 min de prise, au début du rendu (la file
d'attente dit « débruitage de la voix… »). La **force** dit jusqu'où le bruit baisse : à 50 %, 33 dB ; à 100 %,
sans limite, comme l'essai du 26/11. À fond, la voix peut sonner « sous l'eau » : baisse la force jusqu'à ce
qu'elle retrouve son timbre, à l'oreille, avec « Écouter après ».

## La vignette

L'onglet **Vignette**, à côté de la visionneuse : clique dans la ligne de temps pour choisir l'image, glisse-la et
resserre-la à la molette, écris le titre, le sous-titre et trois lignes. Ce qui mord sur l'image s'affiche en rouge.
Dans **Chaîne**, mets le nom et le logo (PNG) de ta chaîne à la place de ceux de VerdierCAM : ils valent pour toutes
tes vignettes. « Écrire la vignette » la pose avec la vidéo (PNG et JPG, dans `YouTube/` de son dossier) ; elle passera 3 s en tête au rendu.

## Rendre

Le bouton **Rendre** : choisis un préréglage (YouTube, YouTube 1440p, Court vertical, Brouillon, Extrait GIF) et
mets-le dans la file ; tu peux continuer à monter pendant ce temps. Chaque préréglage écrit son propre fichier :
YouTube 1440p donne `… montage YouTube 1440p.mp4`, à côté du rendu YouTube, sans l'écraser. La vidéo avec vignette,
elle, vient du dernier rendu YouTube fait (normal ou 1440p) : c'est celle qu'on envoie.

Le rendu passe par la **carte graphique** quand elle sait encoder la vidéo : sous Linux, c'est VAAPI sur une carte AMD
ou Intel, NVENC sur une carte NVIDIA ; sous Windows, NVENC, AMF ou Quick Sync. L'encodage va alors environ deux fois
plus vite. Le Monteur l'essaie une fois, au premier rendu, sur une seconde noire, et retient le résultat. Si la carte
échoue en plein rendu, le rendu est refait avec x264, et x264 sert désormais. Pour essayer de nouveau la carte,
supprime le fichier `encodeur` du dossier des réglages du Monteur.

Pour YouTube, **Avant de rendre** dit en rouge ce qui manque : la vignette pas écrite, le titre vide, le carton de fin
décoché, des sous-titres que tu n'as pas relus dans le panneau Texte. Le bouton de chaque ligne mène où le régler. Tu
peux rendre quand même. Le rendu YouTube donne la vidéo montée, puis,
si la vignette est écrite, la **vidéo avec vignette** : 3 s de vignette en tête, et le carton « Réalisé avec
VerdierCAM », « Le Générique » dessous, 8,6 s à la fin (décoche-le dans l'inspecteur si tu n'en veux pas). Sans
vignette écrite, le carton va à la fin de la vidéo montée elle-même.

L'onglet **Réels**, dans la même fenêtre, propose 3 à 5 passages de 20 à 60 s qui tiennent tout seuls. Ils sont
tirés des sous-titres : il faut donc avoir préparé le montage. Chaque passage commence et finit avec une phrase, et
montre sa phrase d'accroche. Les meilleurs viennent d'abord : un chiffre ou une mesure dite, des gestes, un zoom, la
pièce qui apparaît. **Voir** met la tête de lecture au début du passage. Décoche ceux que tu ne veux pas, puis
**Rendre les réels** : chacun s'écrit dans `Réels/` (`<prise> réel 1.mp4`…). Il est en 1080 × 1920, recadré du
côté de l'action, avec de gros sous-titres en bas, sans vignette ni carton. Les coupes et les zooms du montage y
restent.

## YouTube

L'onglet **YouTube** : titre, description, mots-clés. « Proposer d'après la vignette » les écrit pour toi ;
« Insérer les chapitres » ajoute les chapitres aux bons temps. Ce que YouTube refuserait s'affiche dessous.

Puis : « Copier le titre », « Copier la description », « Copier les mots-clés », « Ouvrir YouTube Studio », et
glisse-y la vidéo avec vignette (« Montrer la vidéo » ouvre son dossier). Dans Studio, mets la vignette (le fichier
JPG, dans `YouTube/` du dossier de la vidéo) dans « Miniature ».

## Où sont les fichiers

- Sous Linux, tout est sous `~/VerdierCAM/Vidéos` : les prises dans `Enregistrements/Copies d'écran`, les projets
  dans `Montages`, les vidéos rangées pour YouTube dans `YouTube`. Sous Windows : Vidéos › Copies d'écran, Vidéos ›
  Projets et Vidéos › YouTube.
- Depuis le rangement du 10/12/2026, au premier lancement, les fiches des vidéos (titres, vignettes, envois)
  suivent leurs vidéos sous `~/VerdierCAM/Vidéos`. Le message du bas le dit, et l'ancien fichier est gardé à côté
  (`~/.local/share/monteur/fiches.json.avant-dossiers-verdiercam`).
- À côté de chaque vidéo : son montage (`… montage.json`), sa webcam (`… webcam.mkv`), sa vignette, ses rendus, sa
  description.
- Les réglages du Monteur : `AppData\Roaming\monteur` sous Windows, `~/.local/share/monteur` sous Linux.

## Licence

Le Monteur VerdierCAM est un logiciel libre, sous licence GPL version 3 ou suivante : son code est sur
https://github.com/atelierduverdier/monteur-verdiercam. Le nom et le logo VerdierCAM restent la marque de l'Atelier du
Verdier. Il s'appuie sur FFmpeg, whisper.cpp, Dear ImGui, wgpu et cpal ; leurs licences sont livrées avec lui.

# Fenêtre seule ou écran entier

Page de chantier. Ouvert le 10/12/2026 sur `claude/fenetre-ou-ecran-c24243`, parti de `claude/une-video-un-dossier`
(c8677d2), la version construite dans la barre des tâches de Christophe.

Christophe, 10/12/2026, après l'idée 16 (`docs/quinze-idees.md`, l'écran entier filmé pour que le navigateur se
voie) : « j'avais prévu de mettre mon bloc-notes au-dessus de VerdierCAM, des fois, pour lire ce que j'ai à dire. Mais
si ça me filme tout l'écran, bah on va tout voir. » Puis : « Oui, ajoute le choix fenêtre seule ou écran entier. »

## Ce qu'on voit

À côté du bouton **Filmer**, deux choix : **Fenêtre seule** et **Écran entier**. La ligne à côté dit ce qui va être
filmé.

- **Fenêtre seule** : la vidéo ne montre que la fenêtre de VerdierCAM. Une fenêtre posée par-dessus (le bloc-notes où
  il lit ce qu'il a à dire) n'y est pas. C'est la fenêtre filmée par le portail de KDE, comme avant l'idée 16, et non
  l'écran entier recadré : un recadrage montrerait le bloc-notes.
- **Écran entier** : l'idée 16 telle quelle. Le navigateur passé devant se voit ; avec deux écrans, la vidéo bascule
  de l'un à l'autre selon la souris (ou l'autre en médaillon).

Le choix est retenu d'une prise à l'autre. La première fois, c'est **Écran entier** : rien ne change pour lui tant
qu'il n'y touche pas.

## Les choix

- **Où le choix est gardé** : un fichier `fenetre-seule` dans le dossier des données du Monteur, présent pour
  « Fenêtre seule », comme la case du médaillon (`medaillon`). Absent : écran entier.
- **Fenêtre seule** : le portail, avec le jeton de VerdierCAM (`portail-verdiercam`), sans KWin. La fenêtre se choisit
  dans le dialogue de KDE la toute première fois, puis elle est reprise sans rien demander. Pas de relevés de place :
  l'image EST la fenêtre, et les gestes de VerdierCAM y tombent tels qu'il les note (le journal brut, comme avant le
  08/12).
- **Écran entier** : rien ne change. KWin dit l'écran de VerdierCAM, l'enregistreur le filme par son nom, KWin note
  la place de la fenêtre et de la souris toutes les demi-secondes, et les gestes sont traduits dans le repère de
  l'écran (`gestes <prise> écran entier.jsonl`). Deux écrans : chacun filmé, collés à l'arrêt.
- **Deux écrans et fenêtre seule** : la fenêtre suffit. Un seul enregistreur, par le portail, quel que soit le nombre
  d'écrans.
- **La décision au même endroit** : `capture::filmer_verdiercam(dossier, cadrage, jeton, décompte)` choisit entre
  les écrans, l'écran de VerdierCAM et le portail, et rend ce qui est filmé. La fenêtre du Monteur n'en écrit que le
  message. Les contrôles passent par la même fonction.
- **Sous Windows** : pas de choix montré. Filmer y filme déjà la fenêtre seule. Offrir l'écran entier demanderait de
  suivre la place de la fenêtre pendant la prise pour traduire les gestes (l'étape 4 de `deux-ecrans.md`) : ce n'est
  pas simple, ce n'est pas fait ici.

## Les étapes

1. Cette page.
2. Le choix gardé, et `capture::filmer_verdiercam` qui décide ; Filmer s'en sert. Contrôles avec le faux
   enregistreur et le faux KWin (`MONTEUR2_PLACE`) : en fenêtre seule, le portail et son jeton, aucun relevé de place
   même quand KWin répond ; en écran entier, l'écran par son nom et sa place notée ; le choix relu.
3. Les deux choix à côté du bouton, et la ligne qui dit ce qui va être filmé (`ligne_filmer`).
4. Le mode d'emploi.

## À vérifier devant l'écran

Une vraie prise en « Fenêtre seule » avec une fenêtre posée par-dessus VerdierCAM : elle ne doit pas se voir. Ça
demande quelqu'un devant l'écran (le dialogue de KDE la première fois, puis la vidéo à regarder).

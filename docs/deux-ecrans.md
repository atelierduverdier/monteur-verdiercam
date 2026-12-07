# Deux écrans : la vidéo suit la souris (chantier, 07/12/2026)

Christophe, 06/12/2026 : « et le monteur supporte le multi écran dans VerdierCAM ? » Puis, entre trois façons de faire,
il a choisi la **bascule d'un écran à l'autre**. Le 07/12/2026, depuis son téléphone, il a laissé le reste au Monteur :
« À côté filmé, le monteur prend la meilleure décision qu'il est possible à ma place. »

## Le problème

VerdierCAM peut mettre sa **3D à côté** dans une fenêtre à part, sur le deuxième écran. Aujourd'hui, le Monteur ne filme
qu'un seul écran : la 3D à côté n'est jamais dans la vidéo. De plus, les gestes faits dans cette fenêtre (clics, molette)
ne sont pas notés dans le journal.

## Ce qu'on veut

Avec deux écrans, « Filmer VerdierCAM » filme **les deux**. À la fin de la prise, le Monteur en fait **une seule vidéo**
qui montre en entier **l'écran où est la souris**. Ensuite, le montage se fait comme aujourd'hui : temps morts, zooms
sur les gestes, voix, carton de fin.

- **Une bascule dure au moins 2 secondes.** Un passage rapide de la souris sur l'autre écran ne fait pas clignoter la
  vidéo.
- **La coupe est nette, sans fondu.** On voit tout de suite qu'on change d'écran.
- **Deux écrans de tailles différentes** : la vidéo prend la taille du plus grand. L'autre écran y est mis à l'échelle,
  avec des bandes noires si ses proportions ne sont pas les mêmes.
- **Sans journal des gestes**, quand VerdierCAM n'a pas été lancé par le Monteur : la vidéo montre l'écran où l'image
  bouge le plus.
- **Un seul écran branché** : rien ne change par rapport à aujourd'hui.
- Les **zooms** se placent sur l'écran montré. Un geste fait sur l'autre écran est ignoré pendant qu'on ne le voit pas.

## Les étapes (une étape = un commit)

1. **VerdierCAM : le journal dit où est la souris.** Le format reste le même, on ajoute seulement des champs, sans
   en retirer :
   - `{"t":..,"type":"ecran","fenetre":"principale"|"a_cote","nom":"DP-1"|null,"l_px":..,"h_px":..}` : quand la souris
     passe d'une fenêtre à l'autre. `nom` est le nom de l'écran selon le système, quand SDL le donne ;
   - les clics, la molette et les relâchés faits dans la 3D à côté sont notés eux aussi, avec `"dans":"a_cote"`. Leurs
     coordonnées sont celles de sa fenêtre, en pixels réels ;
   - un contrôle vérifie que la 3D à côté hors de l'écran (`--capture-a-cote`) écrit ces lignes.

   Cette étape se fait dans le dépôt de VerdierCAM. Elle part avec la livraison suivante de VerdierCAM.
2. **Monteur, Linux : filmer chaque écran.** Quand il y a plusieurs écrans, Filmer VerdierCAM lance un enregistreur par
   écran, appelé par le nom de l'écran (`gpu-screen-recorder -w DP-1`), sans la boîte du portail. Le son va avec le
   premier enregistreur. Chacun note l'heure de sa première image (`-write-first-frame-ts`), pour qu'on puisse les
   caler entre eux.
3. **Monteur : assembler la vidéo qui suit la souris.** À la fin de la prise, le Monteur lit les lignes `ecran` du
   journal, puis colle les morceaux de chaque écran (ffmpeg, un encodage). Il traduit aussi les gestes : un geste fait
   dans la 3D à côté vaut seulement pendant que son écran est montré. Sans journal, il choisit l'écran d'après le
   mouvement de l'image, comme pour les temps morts. Des tests sur deux petites vidéos fabriquées vérifient les
   bascules, la règle des 2 s et les bandes noires.
4. **Monteur, Windows : la même chose avec la capture de Windows** (un `Monitor` par écran). Le mode d'emploi, la page
   `portabilite.md` et la version **0.1.6** viennent ensuite.

## Ce qui n'est pas fait

- Les deux écrans côte à côte dans la vidéo, ou la 3D en médaillon : c'est un autre choix, non retenu.
- Filmer avec deux écrans un VerdierCAM déjà ouvert, quand ce n'est pas le Monteur qui l'a lancé : l'écran se choisit
  encore dans la boîte, comme aujourd'hui.

Une fenêtre qu'on déplace d'un écran à l'autre pendant la prise, elle, est suivie : la ligne `ecran` donne le nom du
nouvel écran.

## À essayer chez Christophe

Brancher le deuxième écran (aujourd'hui, seul DP-1 en 1920 × 1200 est allumé). Faire une prise de 2 minutes avec la 3D
à côté, passer trois fois d'un écran à l'autre, et regarder la vidéo assemblée.

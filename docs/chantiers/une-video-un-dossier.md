# Une vidéo, un dossier

Page de chantier. **Validée le 10/12/2026** : les trois choix ont été décidés pour Christophe par l'orchestrateur, voir
« Les décisions ». **Codé le 10/12/2026** sur `claude/une-video-un-dossier`, voir « Les étapes ». Aucun fichier de
vidéo de Christophe n'a été déplacé : les essais se sont faits sur des prises fabriquées, dans un dossier jetable.

Christophe, 09/12/2026 : « Pour le monteur, niveau amélioration, il faudrait quelque chose qui organise très bien les
répertoires où je fais mes vidéos, avec les sous-titres, les vignettes et tout le reste, bien classé au même endroit
parce que là, j'en mets partout et j'y comprends rien. » Lancé le 10/12/2026 (« Oui, lance-le »), la page seulement.

## Ce qui ne va pas aujourd'hui

Les prises arrivent dans **Vidéos › Copies d'écran**. Tout ce que le Monteur fabrique s'écrit **à côté de la prise**,
sous le nom de la prise suivi d'un suffixe (`noyau::chemin_derive`) :

- la vignette (`… vignette YouTube.png` et `.jpg`) ;
- la description (`… description YouTube.txt`) ;
- les sous-titres (`… montage YouTube.fr.srt`, `… avec vignette.fr.srt`) ;
- le montage (`… montage.json`) et le projet (`….monteur`) ;
- les rendus (`… montage YouTube.mp4`, `… avec vignette.mp4`, `… court.mp4`, `… brouillon.mp4`, `… extrait.gif`,
  `… réel 1.mp4`…) ;
- la webcam (`… webcam.mkv`) et les journaux traduits.

Une prise montée laisse donc une quinzaine de fichiers dans Copies d'écran, mêlés à ceux des autres prises.

Fichier › Nouveau projet existe : un dossier dans **Vidéos › Projets**, où la prise part avec tout ce qui l'accompagne
(`noyau::projets`, `videos::fichiers_lies`). Mais rien n'y oblige, et on l'oublie.

Le cas qui l'a fait le dire : le gnome recto verso du 09/12. Tout est resté dans Copies d'écran :

- la prise ;
- la vignette en .png et en .jpg ;
- la description ;
- deux .srt ;
- le .monteur ;
- le rendu « avec vignette ».

Il y a aussi des copies dans `~/.cache/montage-gnome/`.

## Ce que je propose

### 1. Quand une prise devient un projet, et sous quel nom

**Au premier « Préparer le montage ».** C'est le moment où une prise devient une vidéo qu'on fait vraiment. Avant, une
prise ratée se jette sans laisser de dossier. Le premier rendu viendrait trop tard : la vignette, la description et
les sous-titres sont souvent écrits avant.

- Une prise filmée pendant qu'un projet est ouvert y arrive déjà : rien ne change pour elle.
- Une prise de Copies d'écran part dans un dossier neuf de Vidéos › Projets, avec tout ce qui l'accompagne déjà (le
  déplacement d'aujourd'hui, `videos::deplacer` : rien n'est écrasé, la fiche suit).
- Le message le dit : « Rangée dans Projets › 2026-12-09 Gnome recto verso. » Un bouton **Remettre dans Copies d'écran**
  la remet comme avant, avec tous ses fichiers. Il reste là ensuite, dans le menu de la prise : un déplacement se défait
  toujours.

**Le nom du dossier** : la date de la prise, puis le titre.

- Le titre est celui de la description YouTube, sinon celui de la vignette.
- Tant qu'aucun n'est écrit, le dossier porte la date et l'heure seules : `2026-12-09 14-40`.
- Le jour où le titre s'écrit, le Monteur propose une fois : « Renommer le dossier en “2026-12-09 Gnome recto verso” ? ».
  On dit oui ou non.
- La date en tête range les dossiers dans l'ordre où les vidéos ont été faites.

### 2. Les places fixes dans le dossier

Les noms de fichiers restent ceux d'aujourd'hui : le nom de la prise suivi d'un suffixe. Un projet peut avoir
plusieurs prises (Fichier › Ajouter une prise au projet), et ce préfixe les distingue. Ce qui change : des
sous-dossiers selon ce qu'on fait des fichiers.

```
Projets/2026-12-09 Gnome recto verso/
  <prise>.mp4                     la prise
  <prise> webcam.mkv              sa webcam
  <prise>.monteur                 le projet (Fichier › Enregistrer le projet)
  YouTube/                        tout ce qui part sur YouTube, ensemble
    <prise> montage YouTube.mp4
    <prise> avec vignette.mp4
    <prise> vignette YouTube.png, .jpg
    <prise> description YouTube.txt     (le titre, le texte, les chapitres)
    <prise> montage YouTube.fr.srt, <prise> avec vignette.fr.srt
  Réels/                          les réels, le court vertical, l'extrait GIF
  Brouillons/                     les rendus Brouillon
  Vidéos importées/               les vidéos insérées (existe déjà)
  écrans/                         les écrans bruts d'une prise à deux écrans (existe déjà)
  Monteur/                        ce que le Monteur garde pour lui
    <prise> montage.json, les journaux de VerdierCAM (brut et traduits), les relevés de KWin
```

En ouvrant le dossier, on voit d'abord la prise et son projet. Ce qu'on envoie sur YouTube est dans un seul
sous-dossier. Les fichiers de travail sont rangés à part, sous « Monteur ».

**Le journal brut de VerdierCAM** s'écrit aujourd'hui dans `~/.local/share/monteur/gestes`, jamais à côté de la prise.
À la création du projet, il y serait copié (dans `Monteur/`). Le dossier tiendrait alors tout seul : déplacé ou
sauvegardé, la vidéo se remonterait sans rien chercher ailleurs.

**YouTube et YouTube 1440p** écrivent aujourd'hui le même fichier (`… montage YouTube.mp4`) : le second écrase le
premier. Le 1440p prendrait son nom à lui (`… montage YouTube 1440p.mp4`).

### 3. Tout ce que le Monteur écrit va là, jamais à côté de la prise

Le relevé de chaque endroit du code qui écrit un fichier, le 10/12/2026 sur `claude/quinze-idees` (5387733). Il est
fait par `fs::write`, `File::create`, `OpenOptions`, `rename`, `copy`, `create_dir_all` et `save_png`, hors contrôles.

**A. Ce qui suit la vidéo.** Tout passerait par une seule fonction, `chemin_dans_le_projet(prise, sorte)`, à la place
de `chemin_derive`.

| Ce qui s'écrit | Où dans le code | Aujourd'hui | Demain |
|---|---|---|---|
| La prise filmée (un ou deux écrans, portail) | `appli/src/capture.rs:482-498` | dossier ouvert (Copies d'écran ou le projet) | inchangé |
| La prise de l'enregistreur Windows et son son | `appli/src/enregistreur.rs:332-350`, `:393` | dossier ouvert | inchangé |
| Ses pistes de son (`… bureau.partiel.wav`, `… micro.partiel.wav`), effacées après le mélange, gardées s'il échoue | `appli/src/enregistreur.rs:425` (`media/src/sons.rs:207`) | dossier ouvert | inchangé |
| Les écrans bruts d'une prise à deux écrans | `appli/src/capture.rs:385-409` | `écrans/` à côté | `écrans/` du projet |
| Les morceaux du collage des écrans (provisoires) | `noyau/src/ecrans.rs:461-478` | `<prise>.morceaux/` à côté | inchangé (effacés à la fin) |
| Le journal traduit (deux écrans) | `noyau/src/ecrans.rs:482` | à côté | `Monteur/` |
| Le journal de l'écran entier | `appli/src/capture.rs:446` | à côté | `Monteur/` |
| Les relevés de KWin (`place <prise>.jsonl`) | `appli/src/place_kwin.rs:165`, rangés par `appli/src/capture.rs:453` | à côté | `Monteur/` |
| La webcam (partielle, puis rangée) | `appli/src/webcam.rs:166`, `appli/src/main.rs:348-349` | à côté | à côté de la prise (inchangé) |
| Le montage (`… montage.json`) | `appli/src/etat.rs:171`, `appli/src/main.rs:358`, `:1700` | à côté | `Monteur/` |
| Le projet `.monteur` | `appli/src/main.rs:781-790` | à côté, et une copie où l'on veut | dans le projet (à côté de la prise) |
| La vignette `.png` et `.jpg` | `appli/src/vignette.rs:409-428` | à côté | `YouTube/` |
| La description | `appli/src/youtube.rs:160` (`noyau/src/description.rs:54`) | à côté | `YouTube/` |
| Les sous-titres `.srt` | `rendu/src/lib.rs:922`, `:955` (`noyau/src/sous_titres.rs:322`) | à côté | `YouTube/` |
| Le rendu YouTube, 1440p | `rendu/src/lib.rs:916`, `:909` | à côté | `YouTube/` |
| La vidéo avec vignette | `rendu/src/lib.rs:946`, `:987` | à côté | `YouTube/` |
| Le carton de fin (peint, puis effacé) | `rendu/src/lib.rs:925-927` | à côté | `Monteur/` (toujours effacé) |
| Le WAV de la voix débruitée (provisoire) | `rendu/src/lib.rs:359`, `:431` | à côté du `.partiel` | suit le rendu (effacé à la fin) |
| Court vertical, extrait GIF | `rendu/src/lib.rs:916` (préréglages) | à côté | `Réels/` |
| Brouillon | `rendu/src/lib.rs:916` | à côté | `Brouillons/` |
| Les réels | `appli/src/main.rs:880` | à côté | `Réels/` |
| Les vidéos insérées | `noyau/src/projets.rs:56-79` | `Vidéos importées/` du projet | inchangé |
| Le rangement dans un projet | `noyau/src/videos.rs:155-171` | déplace la prise et ses fichiers liés | les range aussi à leur place |

Un `.partiel` reste toujours dans le dossier de son fichier final (`videos::chemin_partiel`) : il est renommé une fois
fini.

**B. Ce qui appartient au poste, pas à une vidéo.** Ça reste dans `~/.local/share/monteur/` : rien à ranger.

| Ce qui s'écrit | Où dans le code |
|---|---|
| Les fiches (`fiches.json`), et la copie d'un fichier abîmé | `noyau/src/fiches.rs:176`, `appli/src/main.rs:575` |
| Les journaux bruts de VerdierCAM (`gestes/`) | VerdierCAM, dossier créé par `appli/src/main.rs:1186` et `noyau/src/systeme.rs:128` |
| La voix choisie, la webcam choisie | `noyau/src/voix.rs:64`, `appli/src/main.rs:1259-1260` |
| Les jetons du portail, la fenêtre de VerdierCAM (Windows) | `appli/src/capture_windows.rs:108-110` |
| Le chemin de VerdierCAM choisi | `appli/src/main.rs:2852` |
| L'encodeur retenu, le médaillon, la langue des sous-titres, la marque de la vignette, l'accueil vu | `noyau/src/encodeur.rs:153`, `appli/src/main.rs:3004`, `noyau/src/sous_titres.rs:88`, `appli/src/vignette.rs:391`, `appli/src/aide.rs:127` |
| Le verrou d'instance unique | `noyau/src/verrou.rs:66-89` |
| Le journal des plantages | `appli/src/main.rs:3335`, `:3378` |
| Les modèles de transcription téléchargés | `appli/src/telechargement.rs:64`, `:126` |

**C. Les fichiers provisoires**, dans le dossier temporaire et effacés après usage :

- la demande de journal (`noyau/src/systeme.rs:131`) ;
- les scripts de KWin (`appli/src/deja_ouvert.rs:65`, `appli/src/place_kwin.rs:106`) ;
- le son pour whisper (`appli/src/etat.rs:635`) ;
- la description pour l'envoi (`appli/src/youtube.rs:106`).

Rien à ranger.

Un contrôle garderait la règle : après une prise montée de bout en bout, rendus compris, plus aucun fichier neuf à
côté de la prise hors du dossier du projet.

### 4. Les vidéos déjà faites

Elles ne sont **jamais rangées en masse**, ni d'elles-mêmes. Sur une prise ancienne de la liste (une prise de Copies
d'écran qui a déjà des fichiers liés : une vignette, un montage, un rendu), le Monteur propose **« Ranger cette vidéo
dans son dossier »**, une vidéo à la fois :

- une confirmation dit ce qui part et où, fichier par fichier : « 9 fichiers → Projets › 2026-12-09 Gnome recto
  verso », avec la liste et le sous-dossier de chacun ;
- rien ne bouge sans ce oui, pour **cette** vidéo ;
- rien n'est écrasé ni effacé : un fichier qui ne trouve pas sa place reste où il est, et le Monteur le dit ;
- le déplacement se défait : « Remettre dans Copies d'écran » remet chaque fichier là où il était ;
- ce qui est hors de Copies d'écran n'est pas touché (`~/.cache/montage-gnome/` par exemple).

### 5. Le Monteur 1

Un projet était jusqu'ici « simplement un dossier », que le Monteur 1 ouvrait aussi (`noyau/src/projets.rs:1-4`). Avec
des sous-dossiers, le Monteur 1 ne retrouve plus la vignette ni les rendus. **Le Monteur 1 n'est plus suivi pour les
nouveaux projets**, et rien n'est fait pour lui. Un projet d'avant reste lisible par le Monteur 2 : il cherche un
fichier à son ancienne place quand la nouvelle est vide.

## Les décisions

Christophe, 10/12/2026, à qui les trois questions ont été posées : « Tu ferais quoi, toi ? J'en sais rien. Moi, pour
l'instant, je fais pas beaucoup de vidéos ». Les trois choix ont donc été **décidés pour Christophe par
l'orchestrateur** :

1. **Les vidéos à venir sont rangées d'office**, au premier « Préparer le montage ». Les anciennes ne sont jamais
   rangées en masse : « Ranger cette vidéo dans son dossier », une à la fois, avec une confirmation qui dit ce qui part
   où (point 4). Rien n'est jamais effacé ni écrasé, et un déplacement se défait (« Remettre dans Copies d'écran »).
2. **Le dossier racine est Vidéos › Projets**, celui des projets d'aujourd'hui.
3. **Les sous-dossiers du point 2** (`YouTube/`, `Réels/`, `Brouillons/`, `Monteur/`, avec `Vidéos importées/` et
   `écrans/`). Le Monteur 1 n'est plus suivi pour les nouveaux projets (point 5).

S'y ajoutent deux corrections vues en chemin : YouTube 1440p à son propre nom (il écrasait le rendu YouTube), et le
journal des gestes de VerdierCAM copié dans le projet.

## Les étapes

Une étape = un commit, chacune avec son contrôle saboté une fois.

1. `chemin_dans_le_projet` : une seule fonction dit où va chaque fichier. Tous les endroits du tableau A passent par
   elle. La lecture garde l'ancienne place en repli : un projet d'avant s'ouvre toujours.
2. La prise devient un projet au premier « Préparer le montage ». « Remettre dans Copies d'écran » défait le
   déplacement, fichier par fichier.
3. Le nom du dossier proposé quand le titre s'écrit.
4. Le journal brut de VerdierCAM copié dans le projet.
5. YouTube 1440p à son nom.
6. « Ranger cette vidéo dans son dossier » sur une prise ancienne, une à la fois, avec sa confirmation.
7. Le mode d'emploi (« Les prises arrivent… ») et la page `quinze-idees.md` à jour.

| Étape | Commit | Contrôles cargo (rouges avant, verts après, sabotés) | Éprouvé dans l'appli |
|---|---|---|---|
| 1 | 11201f4 | 5 dans rangement, 2 dans videos ; 3 sabotages | — (rien ne crée encore de projet rangé) |
| 2 | 7dde831 | 2 dans projets, 1 mis à jour ; 3 sabotages | rangée d'office, remise, dossier vide retiré ; 1 sabotage |
| 3 | 1572d59 | 1 dans projets ; 3 sabotages | nom proposé, dossier renommé, fiche suivie |
| 4 | f6b2b52 | 2 dans journal ; 2 sabotages | journal copié, revenu à la remise |
| 5 | aac52e2 | 1 dans prereglages ; 2 sabotages | YouTube et 1440p côte à côte dans YouTube/ |
| 6 | 315555c | 1 dans projets ; 2 sabotages | confirmation, puis exactement ce qu'elle dit ; boîtes en capture |
| 7 | ce commit | — | — |

Les essais dans l'appli se jouent dans un KWin virtuel (`outils/voir-fenetre.sh`), avec le binaire de mise au point,
sur des prises fabriquées par ffmpeg dans `~/.cache/monteur-quinze/essai-dossier/`, réglages compris (XDG_DATA_HOME et
MONTEUR2_PROJETS jetables). Les étapes de scénario ajoutées : `preparer_bouton`, `remettre`, `ou`, `proposer_nom`,
`renommer`, `ranger_proposer`, `ranger_oui`.

Pas éprouvé : une vraie prise filmée de bout en bout (VerdierCAM, webcam, deux écrans), Windows, et l'oreille de
Christophe sur la marche à suivre.

# Les dossiers de VerdierCAM

Page de chantier. Ouvert le 10/12/2026 sur `claude/dossiers-verdiercam`, parti de `claude/fenetre-ou-ecran-c24243`
(ecb8e84). Rien n'est poussé.

Christophe, 10/12/2026, d'abord à une autre séance, puis confirmé : « Oui, les deux ». Ce soir-là, tout VerdierCAM a
été rangé sous `~/VerdierCAM` (l'état, le journal et l'annulation : `~/Système/rangement-2026-12-10/LISEZMOI.md`).
Les trois dossiers du Monteur sont devenus de vrais dossiers sous `~/VerdierCAM/Vidéos`, et des liens restent à leur
ancienne place :

| Ancienne place (un lien désormais) | Nouvelle place |
|---|---|
| `~/Vidéos/Copies d'écran`, `~/Studio-VerdierCAM/Enregistrements` | `~/VerdierCAM/Vidéos/Enregistrements/Copies d'écran` |
| `~/Vidéos/Projets`, `~/Studio-VerdierCAM/Montages` | `~/VerdierCAM/Vidéos/Montages` |
| `~/Vidéos/YouTube`, `~/Studio-VerdierCAM/YouTube` | `~/VerdierCAM/Vidéos/YouTube` |

## Ce qui change

- **Les dossiers d'office**, sous Linux : `systeme::videos_verdiercam()` (`~/VerdierCAM/Vidéos`) ;
  `videos::dossier_defaut`, `videos::rangement_defaut`, `projets::racine` et le départ du dialogue « Insérer une
  vidéo » s'en servent. Sous Windows, rien ne change : le dossier Vidéos de Windows.
- **La reprise des fiches**, au lancement, avant de les lire (`dossiers_verdiercam::reprendre_les_fiches`).
  `fiches.json` range chaque fiche sous le chemin CANONIQUE de sa vidéo (`videos::cle`) : à travers les liens, la
  vidéo a désormais pour clé son chemin sous `~/VerdierCAM`, et la fiche écrite sous l'ancien chemin ne se
  retrouvait plus. Chaque ancien chemin (clé de fiche, `projet` d'une fiche, `dossier`, `rangement`, `projets`) est
  récrit vers sa nouvelle place, canonique, si le fichier y est, et si l'ancien chemin, quand il mène encore quelque
  part, mène au même fichier (le lien). Deux fiches pour la même vidéo : réunies, celle sous le nouveau chemin
  d'abord, ses champs vides remplis par l'autre. Une copie de `fiches.json` est gardée avant d'écrire
  (`fiches.json.avant-dossiers-verdiercam`). Une fois faite, la reprise ne trouve plus rien : le fichier n'est plus
  touché. Pas pendant un déroulé d'essai (`MONTEUR2_SCENARIO`).
- **Les projets** (`.monteur`, `montage.json`) ne sont pas récrits. Le champ `video` d'un `montage.json` n'est
  qu'indicatif (récrit à chaque enregistrement) ; ses insertions et sa webcam sont relatives à son dossier. Un
  `.monteur` retrouve sa vidéo à travers le lien, à côté de lui, ou par la même table de déplacements
  (`Projet::retrouver_video`), même quand les liens seront retirés ; il prendra le nouveau chemin à son prochain
  enregistrement. Récrire une trentaine de fichiers, sauvegardes comprises, pour un champ que la lecture sait déjà
  retrouver, c'était plus de risque que de gain.

## Contrôles

- `les_fiches_suivent_les_dossiers_de_verdiercam` : un faux bureau jetable (`VerdierCAM/Vidéos` et des liens dans
  `Vidéos` et `Studio-VerdierCAM`), de fausses fiches sur les anciens chemins. Après la reprise, chaque fiche est
  sous la clé que `videos::cle` donne à sa vidéo, et `Fiches::lire` la retrouve ; deux fiches de la même vidéo sont
  réunies sans rien perdre ; une vidéo disparue et une vidéo ailleurs restent telles quelles ; la copie d'avant est
  identique à l'original ; une deuxième reprise ne fait rien.
- `un_autre_fichier_n_est_pas_pris_pour_le_meme` : à l'ancienne place, un vrai fichier différent du nouveau n'est pas
  récrit ; à travers le lien, si.
- Sabotés une fois, rouges : la reprise qui ne fait rien (les deux), la comparaison « même fichier » retirée (le
  second).

## Essai à blanc (10/12/2026)

Sur une COPIE de `~/.local/share/monteur/fiches.json`, dans le dossier temporaire de la séance (`essai_reprise_sur_une_copie`,
ignoré d'office) ; l'empreinte des vraies fiches vérifiée avant et après : inchangée. Bilan : 25 fiches suivent,
aucune à réunir, 6 autres chemins récrits (`dossier`, `rangement`, `projets`, trois `projet`). 18 fiches restent
sous `~/Vidéos/Copies d'écran` : leurs vidéos n'existent plus nulle part (prises de novembre effacées) ; quatre ont
un titre, aucune n'a été envoyée.

## Ce que Christophe verra au premier lancement

Le message du bas : « Vidéos rangées sous ~/VerdierCAM/Vidéos : 25 fiche(s) les ont suivies, 6 autre(s) chemin(s) mis
à jour. L'ancien fichier est gardé : ~/.local/share/monteur/fiches.json.avant-dossiers-verdiercam. » La liste des
prises est celle de `~/VerdierCAM/Vidéos/Enregistrements/Copies d'écran`, avec leurs titres et leurs vignettes ; les
projets, ceux de `~/VerdierCAM/Vidéos/Montages`. Aux lancements suivants, plus rien.

## Pas touché

Aucun lien retiré dans `~/Vidéos` ni `~/Studio-VerdierCAM` ; rien écrit dans `~/Vidéos`, `~/Documents`, `~/Images`,
`~/Musique` ; les vraies fiches ne sont reprises qu'au premier lancement de Christophe.

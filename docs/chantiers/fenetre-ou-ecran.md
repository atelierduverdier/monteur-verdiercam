# Fenêtre seule ou écran entier

Page de chantier. Ouvert le 10/12/2026 sur `claude/fenetre-ou-ecran-c24243`, parti de `claude/une-video-un-dossier`
(c8677d2), la version construite dans la barre des tâches de Christophe. **Codé le 10/12/2026**, voir « Où on en
est ». Rien n'est poussé.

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

## Où on en est (10/12/2026)

| Étape | État | Contrôles (sabotés une fois, rouges) |
|---|---|---|
| 1 | commitée | — |
| 2–3 | commitées ensemble | appli `la_fenetre_seule_passe_par_le_portail` (faux enregistreur à deux écrans, faux KWin `MONTEUR2_PLACE` : un seul enregistreur, `-w portal` et le jeton de VerdierCAM, aucun relevé de place, rien à coller) ; `l_ecran_de_verdiercam_filme_et_sa_place_notee` passe désormais par `filmer_verdiercam` ; `le_cadrage_est_garde` ; `la_ligne_de_filmer_dit_le_bon_cas` étendu (fenêtre seule, deux écrans sans bascule annoncée, la première fois). Sabotés, rouges : le cadrage ignoré, le choix jamais écrit, les deux écrans annoncés en fenêtre seule |
| 4 | commitée | le mode d'emploi, « Filmer » |

Les deux choix ont été vus dans un KWin virtuel (`outils/voir-fenetre.sh`, déroulé `fenetre_seule; ecran_entier`) :
l'un sous l'autre à côté du bouton, à sa hauteur ; la ligne change dès le clic, le message le confirme, et le fichier
`fenetre-seule` paraît et disparaît.

**Trouvé en route, corrigé à part** (commit « Les modes de la webcam ne sont plus pris pour des écrans ») :
`gpu-screen-recorder --list-capture-options` liste aussi chaque mode de la webcam (`/dev/video0|2304x1536@2hz|yuyv`,
129 lignes avec la C920 de l'atelier). `ecrans_branches` les comptait comme des écrans : la ligne annonçait
« 129 écrans », et Filmer en écran entier, webcam branchée, aurait lancé un enregistreur par ligne. Ce défaut date
des deux écrans (07/12/2026) et il est dans `claude/une-video-un-dossier`, la version de la barre des tâches. Le faux enregistreur des
contrôles liste désormais des modes de webcam comme le vrai.

**Trouvé en route** :

- La construction pour Windows ne passait plus : le menu « Deux écrans : l'autre en médaillon » (idée 14) appelle
  `capture::medaillon_choisi` et `capture::chemin_medaillon`, qui n'existent que sous Linux (`capture.rs`, pas
  `capture_windows.rs`). Déjà ainsi dans `c8677d2`. **Corrigé le 10/12/2026** à la demande de Christophe : le menu
  n'est plus montré sous Windows, où les deux écrans ne sont pas encore filmés (`deux-ecrans.md`, étape 4) ;
  `cargo check` pour Windows passe.
- `preparation_comme_le_monteur1` (noyau) échoue dans un arbre de travail git : `reference.json` contient en dur le
  chemin du dépôt principal. Il ne passe que dans `/home/christophe/Projets/logiciels/monteur-rs`.

**Relecture de l'orchestrateur (10/12/2026)** :

- La veille de la boîte de KDE qui ne vient pas (27/11) ne regardait que le texte du message : en fenêtre seule,
  elle ne se déclenchait plus. Elle porte sur la capture (`Capture::boite_kde_en_retard`) ; contrôle
  `la_boite_de_kde_qui_ne_vient_pas_se_dit_en_fenetre_seule`, saboté rouge.
- Fenêtre seule avec deux écrans : le journal brut garde les gestes de la 3D à côté (`dans`) et les lignes `ecran`,
  et la préparation s'en servait (`analyse::lire_gestes`) : un clic dans la 3D devenait un zoom sur la fenêtre
  principale. Ils sont ignorés (`d_une_autre_fenetre`) ; un journal traduit n'a plus de `dans`, rien n'en est retiré.
  Contrôle noyau `les_gestes_de_l_autre_fenetre_sont_ignores`, saboté rouge.

**Premier essai de Christophe (10/12/2026, 16 h 06)** : « ça m'a enregistré en fait la fenêtre du Monteur. Alors
que j'avais l'application ouverte VerdierCAM. » Ce que KDE garde pour le jeton `portail-verdiercam` (magasin des
permissions, table `screencast`) nommait la fenêtre « Monteur VerdierCAM », application
`fr.atelierduverdier.Monteur2` : la boîte de KDE liste la fenêtre du Monteur à côté de « VerdierCAM », et le titre
des deux contient « VerdierCAM ». Une fois gardée, elle était reprise à chaque prise sans rien demander.
Corrigé : avant de filmer la fenêtre seule, le Monteur lit ce que KDE garde pour le jeton ; s'il y trouve sa propre
identité (en UTF-16, la sérialisation de Qt), il oublie le jeton, la boîte se rouvre, et le message dit de choisir
« VerdierCAM », pas « Monteur VerdierCAM ». Contrôles `le_jeton_qui_vise_le_monteur_se_reconnait` (les octets de chez
lui) et `le_jeton_qui_filme_le_monteur_est_oublie` (faux KDE `MONTEUR2_JETON_KDE`), sabotés rouges ; à la main,
`essai_jeton_kde_sur_le_vrai_bureau` a reconnu son jeton (427 octets, vise le Monteur), en lecture seule.

**Deuxième essai de Christophe (10/12/2026, 17 h 02 et 17 h 06)** : deux prises figées de la première à la dernière
image (75 et 221 s), l'écran d'accueil d'un VerdierCAM de 16 h 11, alors qu'il travaillait dans celui de 16 h 34 ;
trois VerdierCAM étaient ouverts. Rien ne l'a dit.

- *Pourquoi le mauvais* : pour reprendre une fenêtre, KDE ne garde que son application et son titre
  (xdg-desktop-portal-kde, `tryMatchWindows`) : à titre égal, la première de sa liste. Le jeton ne peut pas désigner
  une instance, et la boîte de KDE montre les trois sous le même nom. Oublier le jeton ne suffirait pas ; prévenir
  sans refuser filmerait quand même au hasard.
- *Premier remède (af7ad47), remplacé* : avec plusieurs VerdierCAM, la fenêtre seule ne filmait rien.
- *Précision de Christophe* : « il y avait plusieurs sessions du logiciel VerdierCAM et j'ai pris la mauvaise ».
  C'est lui qui a choisi, dans la boîte de KDE, la mauvaise des trois fenêtres « VerdierCAM ».
- *Remède* : avec plusieurs VerdierCAM ouverts (comptés dans `/proc`), en fenêtre seule, le jeton est oublié et la
  boîte de KDE se rouvre à chaque prise ; avant elle, le message (et une notification, pour le nanoKONTROL2) dit
  laquelle choisir par son titre. Les titres et processus des fenêtres viennent de KWin (le script des relevés liste
  chaque fenêtre principale de VerdierCAM, `Releve::fenetres_verdiercam`) ; le VerdierCAM suivi est celui dont le
  journal de gestes (`gestes … pid<pid>.jsonl`) a été écrit en dernier (`systeme::verdiercam_suivi`). Deux fenêtres
  au même titre : le message le dit, et propose d'ouvrir ou d'enregistrer le document dans le bon, ou l'écran
  entier. Lu sur le vrai bureau (KWin, en lecture seule) : deux VerdierCAM ouverts, tous deux titrés « VerdierCAM » ;
  sans document, le titre est le même partout. VerdierCAM fait son titre en un seul endroit (`MainWindow::MajTitre`) :
  « VerdierCAM — <fichier> » dès qu'un document est ouvert ou enregistré. La ligne à côté du bouton prévient d'avance. Aucune autre instance n'est touchée, rien n'est fermé.
  Contrôles `plusieurs_verdiercam_la_boite_se_rouvre_et_dit_laquelle` (faux KWin à trois fenêtres : jeton oublié,
  portail, le bon titre ; un seul VerdierCAM : jeton gardé), `le_choix_parmi_plusieurs_verdiercam`,
  `le_message_dit_quel_verdiercam_choisir`, `le_verdiercam_suivi_a_ecrit_en_dernier`,
  `les_fenetres_de_verdiercam_se_lisent`, la ligne dans `la_ligne_de_filmer_dit_le_bon_cas`.
- *Rechoisir après l'alerte* : filmée par le portail, l'image figée fait oublier le jeton ; la prise suivante rouvre
  la boîte (`quand_l_image_est_figee`, contrôle `l_image_figee_fait_rechoisir_la_fenetre`).
- *L'image figée pendant la prise* : l'enregistreur écrit son MP4 par fragments (`+hybrid_fragmented`, vu dans le
  programme ; mesuré ici, le fichier partiel se lit après 2 à 4 s, une image clé toutes les 2 s). Ses lignes « damage
  fps » ne servent pas : sur un écran, toujours égales à « update fps ». De 8 à 60 s de prise, toutes les 5 s, les
  images clés de la vidéo partielle sont relues en 160 × 100 gris ; un point compte s'il change de plus de 24
  niveaux. Sur ses vraies prises : les deux figées, 0 point changé, écart maximal 0 sur toutes les images clés ; celle
  de 17 h 14, de 3 à 1 386 points. Image immobile sur quatre images clés et journaux de gestes qui grandissent : la
  notification muette « La prise est figée » et le message. Contrôles `un_regard_sur_l_image` et
  `l_image_figee_se_dit_pendant_la_prise` (un faux enregistreur qui écrit sa vidéo en fragments pendant la prise :
  figée avec gestes, dite ; mire qui bouge, non ; figée sans geste, non). Les gestes comptés sont ceux de tous les
  journaux du dossier : si l'on travaille dans le VerdierCAM filmé, son image bouge, et la veille se tait.

**Deuxième relecture de l'orchestrateur (10/12/2026, de 4ab0e78 à de2fe9f)** :

- *Deux écrans en écran entier* : la veille ne relisait que la vidéo du premier écran. VerdierCAM sur DP-2, un
  document immobile sur DP-1, les gestes qui arrivent : « La prise est figée » sur une bonne prise. Elle relit
  maintenant chaque vidéo partielle ; un seul écran qui bouge, la prise est vivante, figée seulement si tous le
  sont (`regarder_les_ecrans`). Contrôles `deux_ecrans_un_qui_bouge_rien_a_dire` (faux enregistreur d'écrans : DP-1
  figé, DP-2 une mire ; puis les deux figés) et `un_regard_sur_plusieurs_ecrans`.
- *Le choix de la fenêtre seulement en fenêtre seule* : l'écran entier qui retombe sur le portail (un écran, KWin
  muet) effaçait le jeton et parlait de choisir un VerdierCAM. Contrôle : la suite de
  `plusieurs_verdiercam_la_boite_se_rouvre_et_dit_laquelle`.
- *Le fil du regard parti sans répondre* laissait la veille en attente pour toujours : un regard vide, on regardera
  encore. Contrôle `le_regard_perdu_ne_bloque_pas_la_veille`.

Les trois sabotés une fois : rouges.

## À vérifier devant l'écran

Une vraie prise en « Fenêtre seule » avec une fenêtre posée par-dessus VerdierCAM : elle ne doit pas se voir. Ça
demande quelqu'un devant l'écran (le dialogue de KDE la première fois, puis la vidéo à regarder).

Et une vraie prise en « Écran entier », la webcam branchée : un seul écran filmé (DP-1), la ligne sans « écrans ».

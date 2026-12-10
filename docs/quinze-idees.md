# Quinze idées (et une seizième) pour un Monteur plus simple, plus efficace, plus riche (chantier, 07/12/2026)

Christophe, 07/12/2026, depuis son téléphone : « comment pourrait-on encore améliorer ce monteur pour qu'il soit encore plus
sympathique, efficace, avec plus d'options, plus simple d'utilisation ? Qu'est-ce que tu pourrais proposer ? » Puis, sur
les quinze propositions : « on va prendre tout ce qu'il propose, on va le prendre et on va le faire dès maintenant,
tranquillement ». Les choix recommandés ci-dessous sont donc pris d'office.

Les idées partent de ses vraies prises :
- le gnome, filmé pendant 30 min sans journal des gestes, avec un VerdierCAM lancé avant le Monteur ;
- sa fin montée à la main : vidéos de la machine, photos, carton refait ;
- 296 temps morts à trier ;
- les cinq réels découpés à part ;
- la boîte de KDE ;
- les deux écrans.

**Règles du chantier**
- Une étape, un commit, avec des tests verts. On pousse au fil de l'eau.
- Pas de nouvelle version publiée sans le mot de Christophe.
- La partie VerdierCAM (idée 1) se fait sur une branche à part de verdiercam-imgui, partie de main. L'orchestrateur la
  fusionne après la suite entière à 0 rouge et un G-code identique.

## Les quinze idées et les choix pris

### Plus simple

1. **Les gestes notés, même si VerdierCAM est déjà ouvert** (moyen, deux dépôts).
   - Ce qu'on voit : « Filmer VerdierCAM » sur un VerdierCAM déjà ouvert dit « gestes notés ✓ », sans avoir à le fermer.
   - Choix : le Monteur pose une **demande**, un petit fichier `verdiercam-journal-video` dans le dossier d'exécution de
     l'utilisateur (`$XDG_RUNTIME_DIR`, ou le dossier temporaire sous Windows). Le fichier contient le dossier où écrire
     le journal.
   - Les règles ajoutées le 09/12/2026, après la relecture de la 1.2.52 (M6, m5, m6) :
     - La demande dit aussi `monteur <pid>`, et `verdiercam <pid>` quand le Monteur sait lequel il filme. Seul ce
       VerdierCAM répond. Une demande dont le Monteur est fermé est ignorée, et un journal ouvert se ferme.
     - Chaque VerdierCAM écrit dans son propre fichier, son pid dans le nom : `gestes <date> pid<N>.jsonl`.
     - La demande et le journal sont créés neufs, sans suivre de lien symbolique ; VerdierCAM ne lit qu'une demande à
       ce compte.
     - Un refus, ou un dossier impossible à ouvrir, ne se dit qu'une fois.
   - VerdierCAM regarde ce fichier une fois par seconde. S'il le trouve, et s'il n'écrit pas déjà de journal, il ouvre un
     journal neuf (même format 1). Quand la demande disparaît, il le ferme. Le Monteur retire la demande à l'arrêt de la
     prise.
   - Le Monteur dit « gestes notés ✓ » quand un nouveau `gestes *.jsonl` apparaît dans les 3 s. Sinon (un VerdierCAM plus
     ancien), il garde l'avertissement d'aujourd'hui.
   - Rien ne change pour un VerdierCAM lancé par le Monteur.
2. **Plus jamais la boîte de KDE** (petit à moyen ; Linux).
   - Ce qu'on voit : on clique sur Filmer et ça filme, même avec un seul écran.
   - Choix : « Filmer VerdierCAM » filme l'écran par son nom, comme pour les deux écrans (`-w DP-1`, sans portail). La
     vidéo est ensuite recadrée sur la fenêtre de VerdierCAM, d'après sa place donnée par KWin (le même petit script que
     pour retrouver une fenêtre, `deja_ouvert.rs`). Fenêtre plein écran ou place inconnue : l'écran entier.
   - Le portail ne sert plus que de secours, si l'enregistreur refuse l'écran.
3. **Un seul bouton Filmer, qui devine** (petit).
   - Ce qu'on voit : un seul bouton Filmer dans le ruban. Une ligne dessous dit ce qu'il va faire : « VerdierCAM ouvert :
     sa fenêtre, gestes notés », « VerdierCAM lancé et filmé », « deux écrans : la vidéo suivra ta souris ».
   - Choix : « Filmer une autre fenêtre ou tout l'écran… » passe dans le menu Fichier, à côté d'Enregistrement simple.
4. **La liste « Avant de rendre »** (petit).
   - Ce qu'on voit : dans la boîte Rendre, ce qui manque est en rouge : vignette pas écrite, titre vide, carton de fin
     absent, sous-titres pas relus (le texte n'a pas été ouvert). Un clic sur la ligne mène à l'endroit à remplir.
   - Choix : la liste prévient sans bloquer. « Rendre quand même » reste possible.
5. **Les vidéos et photos du téléphone d'un glisser** (moyen).
   - Ce qu'on voit : on glisse des vidéos et des photos dans le Monteur. Elles se rangent à la fin de la prise, dans
     l'ordre de leurs heures, avec 0,5 s de fondu entre chacune.
   - Choix :
     - le bruit de la machine est baissé à −26 LUFS, comme pour le gnome ;
     - une photo dure 3,5 s, cadrée au centre ;
     - chaque morceau se glisse et se raccourcit dans la ligne de temps, comme une vidéo intercalée ;
     - l'heure d'un morceau vient de ses métadonnées ou de son nom (`VID_093905`).

### Plus efficace

6. **Des temps morts plus malins sans journal** (moyen).
   - Ce qu'on voit : après « Préparer le montage », les longs moments sans voix et sans mouvement sont déjà coupés. Ceux
     où la machine ou un calcul bouge tout seul passent en accéléré ×4. Il ne reste à cocher que les cas douteux.
   - Choix (sans journal) :
     - un silence d'au moins 4 s, où l'image bouge moins que le seuil d'immobilité : coupé d'office ;
     - un silence où l'image bouge (déjà accéléré aujourd'hui) : accéléré d'office ;
     - le reste : proposé, décoché, comme aujourd'hui.
   - Avec journal, rien ne change.
7. **Le montage prêt dès l'arrêt** (gros).
   - Ce qu'on voit : quand on arrête la prise, les coupes, les zooms et les sous-titres sont déjà posés.
   - Choix : pendant la prise, le Monteur analyse les minutes déjà écrites : silences, mouvement de l'image, voix pour les
     sous-titres. À l'arrêt, il ne reste que la dernière minute.
   - Cela demande une vidéo lisible pendant qu'elle s'écrit (un format en fragments). On fait d'abord un essai jetable
     avec l'enregistreur ; sans ça, l'étape s'arrête là et le dit.
8. **Un rendu plus rapide** (moyen).
   - Ce qu'on voit : la barre de rendu avance environ deux fois plus vite.
   - Choix : l'encodeur de la carte graphique quand ffmpeg en trouve un qui marche (essayé une fois sur une seconde
     noire, au premier rendu ; le résultat est retenu). Sinon x264, comme aujourd'hui.
   - Le préréglage Brouillon le prend toujours ; YouTube le prend avec un débit assez haut pour ne pas perdre en qualité.
9. **Relire en 5 minutes** (petit).
   - Ce qu'on voit : un bouton « ×2 » près de Lire. En relecture, la touche R pose une marque « à revoir » dans la ligne
     de temps. Les marques se sautent avec Tab.
10. **Les deux écrans collés sans attendre** (moyen).
    - Ce qu'on voit : la prise s'ouvre tout de suite. Le collage des deux écrans se finit pendant qu'on monte, une barre
      dit où il en est, et la prise se remplace d'elle-même quand il est fini.

### Plus d'options

11. **Les réels proposés tout seuls** (gros).
    - Ce qu'on voit : un onglet « Réels » propose 3 à 5 extraits verticaux de 20 à 60 s, chacun avec sa phrase
      d'accroche lue dans la transcription. On coche ceux qu'on garde, puis « Rendre les réels ».
    - Choix pour trouver les extraits :
      - un extrait commence au début d'une phrase et finit à la fin d'une phrase ;
      - il est noté d'après la voix (une phrase avec un chiffre, une mesure ou une affirmation courte vaut plus), les
        gestes et les zooms, et la pièce qui apparaît (mouvement d'image fort après un calme) ;
      - les extraits ne se chevauchent pas.
    - Choix pour le rendu :
      - le préréglage « Court vertical 9:16 » existant, recadré sur le zoom en cours, sinon au centre ;
      - de gros sous-titres en bas ;
      - pas de vignette ni de carton (un réel tient tout seul).
12. **Des chapitres automatiques** (petit, en grande partie déjà là).
    - Ce qu'on voit : les chapitres Croquis, Usinage, Relief… posés d'après le journal, et « Insérer les chapitres »
      dans YouTube.
    - Choix : `chapitres_des_ateliers` existe déjà. L'étape les pose d'office à « Préparer le montage » quand il y a un
      journal, sans écraser ceux qu'on a écrits. Les chapitres de moins de 10 s sont fusionnés, parce que YouTube les
      refuse. Sans journal, aucun chapitre inventé.
13. **Un modèle de fin réutilisable** (moyen).
    - Ce qu'on voit : « Enregistrer comme fin d'atelier » garde la suite de la fin (morceaux, photos, carton). « Appliquer
      la fin d'atelier » la remet à la vidéo suivante, en un clic.
    - Choix : le modèle garde la forme (durées, fondus, niveau du son, carton), pas les fichiers. Pour les morceaux, il
      propose les vidéos du téléphone glissées avec l'idée 5.
14. **Les deux écrans ensemble, en option** (moyen).
    - Ce qu'on voit : une case « Montrer l'autre écran en médaillon ». Elle met l'autre écran dans un coin, au quart de la
      largeur, au lieu de basculer.
    - Choix : la bascule reste d'office. Le médaillon va du côté où la souris n'est pas.
15. **Une musique douce sous les passages sans voix** (moyen).
    - Ce qu'on voit : dans l'inspecteur du montage, « Musique : choisir un fichier… ». Elle joue sous les passages sans
      voix (les accélérés compris) et baisse toute seule sous la voix.
    - Choix : seulement un fichier à lui (rien n'est fourni). Elle est baissée de 18 dB sous la voix, avec 1 s de fondu,
      et coupée pendant le carton.

16. **Le navigateur se voit aussi** (moyen ; Linux d'abord). Ajoutée le 07/12/2026. Christophe : « J'enregistre mon
    écran de VerdierCAM, mais parfois je dois passer sous le navigateur afin de montrer comment je fais pour utiliser
    l'IA pour changer une photo en niveau de gris. Mais du coup, ça se voit pas. »
    - Aujourd'hui, avec un seul écran, Filmer VerdierCAM filme la fenêtre seule (le portail), et le navigateur
      n'apparaît pas. Avec l'étape D, c'est la zone de la fenêtre qui est filmée : le navigateur se voit seulement là
      où il la recouvre. Avec deux écrans, chaque écran est filmé en entier, mais la vidéo ne bascule que sur les
      lignes `ecran` du journal, que VerdierCAM écrit quand la souris passe d'une de SES fenêtres à l'autre. Un
      navigateur ouvert sur l'autre écran reste donc invisible. Les zooms supposent aussi la fenêtre en haut à gauche
      de son écran.
    - Ce qu'on voit : rien de neuf. Filmer filme l'écran entier où est VerdierCAM, et le passage au navigateur est
      dans la vidéo.
    - Choix : l'écran entier, appelé par son nom (`gpu-screen-recorder -w DP-1`), sans le portail. Pendant la prise,
      le Monteur demande à KWin toutes les demi-secondes la place de la fenêtre de VerdierCAM et celle de la souris.
      Il les note à côté de la prise (`place <prise>.jsonl`). Les gestes sont décalés de la place de la fenêtre à leur
      instant : les zooms restent justes même si la fenêtre n'est pas agrandie ou si elle bouge. Avec deux écrans, la
      bascule suit la souris d'après KWin, même hors de VerdierCAM. Hors de VerdierCAM, il n'y a pas de geste, donc
      pas de zoom : on voit l'écran entier. Sans KWin, c'est le portail, comme avant. Sous Windows, ce sera la
      capture de l'écran et la place de la fenêtre (avec l'étape 4 de `deux-ecrans.md`).
    - À savoir : les notifications de l'écran entier se verront. Il vaut mieux mettre « Ne pas déranger » pendant la
      prise. Le Monteur ne change pas ce réglage tout seul.

## Le plan, dans l'ordre

Les priorités d'abord (1, 4, 2, 6, 11), puis le reste du plus petit au plus gros (12, 3, 9, 5, 13, 14, 15, 10, 8, 7).
L'idée 16, ajoutée en route, passe juste après H (étape Q) : c'est un vrai manque dans ses prises, et elle
s'appuie sur la place de la fenêtre donnée par KWin (étape D).
Chaque étape a ses contrôles. Un contrôle neuf est saboté une fois pour le voir rouge.

| Étape | Idée | Contrôles |
|---|---|---|
| A | 1, côté VerdierCAM (branche `journal-sur-demande`) | un scénario : la demande posée pendant la prise ouvre un journal, la demande retirée le ferme (ligne « fin ») ; sans demande, rien d'écrit. Puis la suite entière, et un G-code identique sur 5 016 programmes |
| B | 1, côté Monteur | test noyau : le chemin de la demande et son contenu ; test appli avec un faux VerdierCAM (un script qui écrit un journal quand la demande paraît) : « gestes notés ✓ », la demande retirée à l'arrêt ; sans réponse, l'avertissement d'aujourd'hui |
| C | 4 | test noyau `avant_de_rendre` : chaque manque (vignette, titre, carton, texte pas relu) dit une fois ; rien quand tout est là |
| D | 2 | test noyau : le recadrage d'après la place de la fenêtre (dedans, dehors, plein écran) ; test appli : un faux enregistreur filmé par son nom, la commande de recadrage |
| E | 6 | test noyau sur des silences et un mouvement fabriqués : immobile coupé d'office, mouvement accéléré, court laissé proposé ; avec journal, rien de changé |
| F | 11 | test noyau : les extraits sur une transcription et des zooms fabriqués (bornés aux phrases, 20 à 60 s, sans chevauchement, les mieux notés d'abord) ; test de rendu sur une petite vidéo : 1080 × 1920, durée, son |
| G | 12 | test noyau : chapitres d'office, ceux qu'on a écrits gardés, moins de 10 s fusionnés |
| H | 3 | test appli : la ligne dit le bon cas (ouvert, à lancer, deux écrans) |
| Q | 16 (faite juste après H) | test noyau : les gestes décalés de la place de la fenêtre à leur instant (fenêtre déplacée pendant la prise), la bascule d'après la souris quand elle sort de VerdierCAM ; test appli : un faux enregistreur appelé par le nom de l'écran, le fichier `place` écrit pendant la prise |
| I | 9 | test noyau : la marque posée, sautée avec Tab, gardée dans le projet |
| J | 5 | test noyau : ordre par l'heure (métadonnée, nom de fichier), durée d'une photo ; test de rendu : fondu, niveau du son |
| K | 13 | test noyau : le modèle enregistré, relu, appliqué |
| L | 14 | test noyau : la place du médaillon selon la souris ; test de rendu sur deux couleurs |
| M | 15 | test de rendu : la musique sous un silence, baissée sous un son de voix fabriqué |
| N | 10 | test appli : la prise ouverte avant la fin du collage, puis remplacée |
| O | 8 | test : l'essai de l'encodeur retenu, le repli sur x264 quand l'encodeur échoue |
| P | 7 | l'essai jetable d'abord (vidéo lisible pendant qu'elle s'écrit) ; puis test : l'analyse par tranches donne les mêmes coupes que l'analyse entière |

À chaque étape :
- le mode d'emploi (`docs/mode-emploi.md`) est mis à jour ;
- un court rapport part à l'orchestrateur après chaque groupe : A–B, C–D, E–F, puis le reste ;
- les constructions restent au débogage, à -j4, et seulement quand l'orchestrateur a dit « à toi ».

## Où on en est (09/12/2026)

Sur la branche `claude/quinze-idees` du Monteur ; rien n'est poussé, rien n'est publié.

| Étape | État | Contrôles (sabotés une fois, rouges) |
|---|---|---|
| A | commitée dans VerdierCAM, branche `claude/journal-sur-demande-2` (353fc1332), à fusionner par l'orchestrateur | `journal_video_sur_demande` ; saboté : la demande retirée ne ferme plus le journal |
| B | commitée | noyau `la_demande_se_pose_se_lit_et_se_retire` ; appli `la_reponse_a_la_demande`, `la_demande_avec_un_faux_verdiercam` (un script shell fait le faux VerdierCAM) ; sabotés : la demande jamais retirée, la réponse jamais vue |
| C | commitée | noyau `avant_rendre::tests` (chaque manque dit une fois, rien quand tout est là, rien hors YouTube) ; saboté : le carton décoché pas signalé |
| D | commitée | noyau `la_place_de_la_fenetre_devient_une_zone` ; appli `la_fenetre_se_filme_a_sa_place` (les arguments de l'enregistreur) ; sabotés : la zone en tailles impaires, la zone pas passée à l'enregistreur. La zone a ensuite cédé la place à l'écran entier (étape Q) ; ses deux contrôles sont partis avec elle. Le script de KWin a été essayé sur le vrai bureau le 09/12 (en lecture seule) : il trouve la fenêtre de VerdierCAM et la souris en 0,03 s |
| E | commitée | noyau `temps_morts::tests` (immobile coupé, mouvement accéléré, court ou un peu bougé laissé proposé ; avec journal rien ne change) ; saboté : un long silence coupé même quand l'image bouge |
| F | commitée | noyau `reels::tests` (bornés aux phrases, 20 à 60 s, sans chevauchement, les mieux notés d'abord, la pièce qui apparaît, le cadre dans l'image, le montage borné sans carton), `un_reel_rendu_suit_sa_prise` ; rendu `reel_vertical_recadre` (1080 × 1920, 3 s, son, recadré du côté de l'action) ; sabotés : les chevauchements acceptés, le recadrage toujours à gauche, le réel qui ne suit plus sa prise |
| G | commitée | noyau `tests_chapitres` (posés d'office, ceux qu'on a écrits gardés, moins de 10 s fusionnés, comptés une fois monté) ; sabotés : les proposés tout près d'un chapitre déjà posé gardés (resté vert d'abord : la fusion le couvrait ; un cas ajouté, où seul ce filtre compte, l'a rendu rouge), la fusion arrêtée |
| H | commitée | appli `la_ligne_de_filmer_dit_le_bon_cas` ; saboté : la ligne qui oublie les deux écrans |
| Q | commitée | noyau `les_gestes_suivent_la_place_de_la_fenetre` (fenêtre déplacée pendant la prise, écran de droite à 150 %), `la_souris_fait_basculer_hors_de_verdiercam`, `les_releves_s_ecrivent_et_se_relisent`, `les_releves_suivent_leur_prise` ; appli `l_ecran_de_verdiercam_filme_et_sa_place_notee` (faux enregistreur appelé par `-w DP-1`, faux KWin `MONTEUR2_PLACE`, le fichier `place` à côté de la prise) ; à la main, `essai_kwin_sur_le_vrai_bureau` (4 relevés en 2 s). Sabotés, rouges : les gestes pas décalés, la souris comptée sans l'heure de la prise, les relevés qui ne suivent pas la prise rangée, le fichier `place` jeté, un relevé toutes les 5 s |
| I | commitée | media `etirement::tests` (×2 : deux fois plus court, à 440 Hz comme l'original, même volume, sans saut au recollage ; ×1 tel quel) ; noyau `les_marques_a_revoir` (posée, retirée au même endroit, Tab et Maj+Tab, un poil avant la marque où l'on vient de sauter, gardées dans le montage) ; sabotés : la vitesse oubliée, la recherche de phase retirée (413 Hz au lieu de 440), le pas de Tab à zéro (resté vert d'abord : un cas ajouté, la tête un poil avant la marque, l'a rendu rouge), les marques pas relues |
| L | commitée (avant J et K : elle touche `ecrans.rs`, tout juste repris pour Q) | noyau `le_medaillon_va_ou_la_souris_n_est_pas` (le côté opposé à la souris, un écart de moins de 2 s ignoré, la souris sur l'autre écran sans effet, sans relevé à droite) ; rendu `l_autre_ecran_en_medaillon` (un écran rouge en entier, le bleu en bas à gauche, la souris à droite) ; le script de KWin donne la place de chaque écran, vu sur le vrai bureau. Sabotés, rouges : le côté inversé, le côté pas lissé, la case ignorée |
| O | commitée (avant J et K) | noyau `encodeur::tests` (le choix retenu repris sans essai ; sinon le premier qui marche, retenu ; aucun : x264 ; les arguments de chaque encodeur ; le débit selon la sortie) ; rendu `l_encodeur_de_la_carte_qui_echoue_repasse_par_x264` (VAAPI sur un périphérique qui n'existe pas : rendu refait avec x264, `repli` dit) ; à la main, `essai_vaapi_sur_cette_machine` (h264 par la Radeon RX 7600, sans repli). Mesure : 10 s en 1920 × 1200, 1,3 s contre 2,7 s, SSIM 0,998. Sabotés, rouges : le retenu ignoré, VAAPI sans hwupload, pas de repli, le brouillon au gros débit. VAAPI refuse les images de moins de 128 px : elles passent par x264 sans échec |
| M | commitée (avant J et K) | rendu `la_musique_baisse_sous_la_voix` (une « voix » à 300 Hz de 2 à 4 s, une musique de 3 s à 1 000 Hz : elle joue sous le silence, baisse de plus de 12 dB sous la voix, remonte ensuite en boucle ; la voix ne bouge pas ; la durée reste celle de la prise). Sabotés, rouges : pas de baisse (compresseur retiré), pas de boucle, la musique ignorée. Niveau doux −12 dB, baissée par un compresseur à clé (la voix), 0,15 s pour descendre, 1 s pour remonter. Le choix du fichier est dans l'inspecteur du montage ; pas encore entendue sur une vraie voix. Trouvé en chemin : l'AAC d'ffmpeg 9.1 en mono à 192k tourne à vide sur un silence pur ; le rendu sort en stéréo et n'est pas touché |

## Ce qui n'est pas fait

- Étape F : le recadrage d'un réel reste le même tout du long. Il est placé au centre des zooms de l'extrait, pesés
  par leur durée, et ne suit pas chaque zoom. Les sous-titres s'écrivent dans la bande gardée.
- Étape H : le bouton du nanoKONTROL2 pour filmer fait désormais comme le bouton Filmer du ruban : il filme VerdierCAM.
- Étape I : l'étirement du son a été vérifié sur des sons fabriqués, pas encore à l'oreille sur une vraie voix. À
  écouter au premier essai ; une voix qui « tremble » demanderait des fenêtres plus longues (`FENETRE_S`).

## Une idée de plus, notée le 09/12/2026 : tout d'une vidéo au même endroit

Christophe, 09/12/2026 : « Pour le monteur, niveau amélioration, il faudrait quelque chose qui organise très bien les
répertoires où je fais mes vidéos, avec les sous-titres, les vignettes et tout le reste, bien classé au même endroit
parce que là, j'en mets partout et j'y comprends rien. »

Ce qui existe déjà : Fichier › Nouveau projet fait un dossier dans Vidéos › Projets, et la prise y part avec son
montage, sa vignette, ses rendus et ses vidéos insérées (mode d'emploi, « Les prises arrivent… »). Mais rien n'y oblige.
Le montage du gnome recto verso du 09/12 est resté dans Copies d'écran : la prise, la vignette .png et .jpg, la
description, deux .srt, le .monteur et le rendu « avec vignette ». Il y a aussi des copies dans
`~/.cache/montage-gnome/`. C'est le cas qui l'a fait le dire.

L'idée :
- chaque prise montée devient un projet d'elle-même, au premier « Préparer le montage » ou au premier rendu ;
- dans son dossier, toujours les mêmes places : la prise, le projet, les sous-titres, la vignette, la description et les
  chapitres, les rendus (YouTube, réels) ;
- ce que le Monteur écrit va dans ce dossier, jamais à côté de la prise.

À lui demander le jour venu : ranger seulement les vidéos à venir, ou aussi remettre en ordre celles qui existent ? Ce
sont des fichiers à lui : on ne les déplace qu'avec son accord, vidéo par vidéo.

**Fait le 10/12/2026**, sur la branche `claude/une-video-un-dossier` : page `docs/chantiers/une-video-un-dossier.md`
(validée, les choix décidés pour Christophe par l'orchestrateur), sept étapes commitées. Pas encore fusionné.

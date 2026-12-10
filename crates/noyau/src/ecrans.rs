//! DEUX ÉCRANS : LA VIDÉO SUIT LA SOURIS (07/12/2026, `docs/deux-ecrans.md`). Christophe, 06/12/2026 : « et le monteur
//! supporte le multi écran dans VerdierCAM ? », puis, sa 3D à côté sur le deuxième écran, le choix de la bascule d'un
//! écran à l'autre (« le monteur prend la meilleure décision qu'il est possible à ma place »).
//!
//! Chaque écran est filmé à part. À la fin de la prise, une seule vidéo se colle : elle montre en entier l'écran où est
//! la souris, d'après les lignes `ecran` du journal (VerdierCAM les écrit quand la souris passe d'une fenêtre à
//! l'autre), sinon d'après l'écran où l'image bouge le plus. Un passage de moins de `TENUE` ne fait pas basculer : la
//! vidéo ne clignote pas.
//!
//! Le journal est ensuite TRADUIT dans le repère de cette vidéo (`traduire_journal`) et posé à côté d'elle : l'analyse
//! des gestes (zooms, étiquettes, temps morts) le lit comme celui d'une prise d'un seul écran, sans rien savoir des deux.
//!
//! L'ÉCRAN ENTIER (08/12/2026, `docs/quinze-idees.md`, idée 16) : avec un seul écran aussi, Filmer VerdierCAM filme
//! l'écran entier où il est, pour que le navigateur ouvert à côté se voie. KWin dit, toutes les demi-secondes, où sont
//! sa fenêtre et la souris (`Releve`, noté dans `place <prise>.jsonl`) : la traduction décale les gestes de la place de
//! la fenêtre à leur instant, et avec deux écrans la vidéo suit la souris même hors de VerdierCAM.

use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::analyse::IMAGES_PAR_S;
use crate::journal::Journal;

/// Un passage plus court ne fait pas basculer la vidéo (s).
pub const TENUE: f64 = 2.0;
/// Sans journal, un écran dont l'image bouge moins que ça (0–255 en moyenne) ne prend pas la main.
pub const MOUVEMENT_MIN: f64 = 0.3;
/// La fenêtre principale de VerdierCAM, et sa 3D à côté, comme les nomme le journal.
pub const PRINCIPALE: &str = "principale";

/// Un bout de la vidéo assemblée : de `debut` à `fin` (s de la prise), l'écran `ecran` (indice dans les sources).
#[derive(Debug, Clone, PartialEq)]
pub struct Morceau {
    pub debut: f64,
    pub fin: f64,
    pub ecran: usize,
}

/// Un écran filmé.
#[derive(Debug, Clone, PartialEq)]
pub struct Source {
    /// Son nom pour le système (`DP-1`), celui que l'enregistreur a filmé.
    pub nom: String,
    pub chemin: PathBuf,
    pub largeur: u32,
    pub hauteur: u32,
    /// Le temps de cette vidéo = le temps de la prise + `avance` (elle a commencé `avance` s plus tôt).
    pub avance: f64,
}

/// La souris passe dans une fenêtre de VerdierCAM : instant (s du journal), fenêtre, écran (nom du système, s'il est
/// connu) et taille de cet écran en pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct Passage {
    pub t: f64,
    pub fenetre: String,
    pub ecran: Option<String>,
    pub taille: Option<(f64, f64)>,
}

fn nombre(e: &Map<String, Value>, nom: &str) -> Option<f64> {
    e.get(nom).filter(|v| v.is_number()).and_then(Value::as_f64)
}

/// La fenêtre de VerdierCAM où un geste a eu lieu : `dans` le dit pour la 3D à côté, la principale sinon.
fn fenetre_de(e: &Map<String, Value>) -> String {
    e.get("dans").and_then(Value::as_str).filter(|s| !s.is_empty()).unwrap_or(PRINCIPALE).to_string()
}

/// Les lignes `ecran` du journal.
pub fn passages(journal: &Journal) -> Vec<Passage> {
    journal
        .evenements
        .iter()
        .filter(|e| e.get("type").and_then(Value::as_str) == Some("ecran"))
        .map(|e| Passage {
            t: nombre(e, "t").unwrap_or(0.0) / 1000.0,
            fenetre: e.get("fenetre").and_then(Value::as_str).unwrap_or(PRINCIPALE).to_string(),
            ecran: e.get("nom").and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_string),
            taille: nombre(e, "l_ecran").zip(nombre(e, "h_ecran")),
        })
        .collect()
}

/// L'écran filmé qui correspond à un passage : par son nom, sinon par sa taille quand elle n'est qu'à un seul.
fn source_du_passage(p: &Passage, sources: &[Source]) -> Option<usize> {
    if let Some(nom) = &p.ecran
        && let Some(i) = sources.iter().position(|s| &s.nom == nom)
    {
        return Some(i);
    }
    let (l, h) = p.taille?;
    let memes: Vec<usize> =
        (0..sources.len()).filter(|&i| sources[i].largeur as f64 == l && sources[i].hauteur as f64 == h).collect();
    (memes.len() == 1).then(|| memes[0])
}

/// Des bouts qui se suivent, de 0 à `duree`, sur l'écran de chaque instant de bascule : (instant, écran), dans l'ordre.
fn depuis_bascules(bascules: &[(f64, usize)], duree: f64) -> Vec<Morceau> {
    let mut morceaux: Vec<Morceau> = Vec::new();
    for (i, &(t, ecran)) in bascules.iter().enumerate() {
        let debut = if i == 0 { 0.0 } else { t.clamp(0.0, duree) };
        let fin = bascules.get(i + 1).map_or(duree, |b| b.0.clamp(0.0, duree));
        if fin > debut {
            morceaux.push(Morceau { debut, fin, ecran });
        }
    }
    lisser(morceaux, TENUE)
}

/// Les bouts de moins de `tenue` vont à leur voisin (celui d'avant, ou celui d'après pour le premier) ; deux bouts
/// voisins du même écran n'en font qu'un.
pub fn lisser(mut morceaux: Vec<Morceau>, tenue: f64) -> Vec<Morceau> {
    let fusionner = |m: &mut Vec<Morceau>| {
        let mut i = 1;
        while i < m.len() {
            if m[i].ecran == m[i - 1].ecran {
                m[i - 1].fin = m[i].fin;
                m.remove(i);
            } else {
                i += 1;
            }
        }
    };
    fusionner(&mut morceaux);
    loop {
        if morceaux.len() < 2 {
            return morceaux;
        }
        let court = (0..morceaux.len())
            .filter(|&i| morceaux[i].fin - morceaux[i].debut < tenue)
            .min_by(|&a, &b| (morceaux[a].fin - morceaux[a].debut).total_cmp(&(morceaux[b].fin - morceaux[b].debut)));
        let Some(i) = court else { return morceaux };
        if i == 0 {
            morceaux[1].debut = morceaux[0].debut;
        } else {
            morceaux[i - 1].fin = morceaux[i].fin;
        }
        morceaux.remove(i);
        fusionner(&mut morceaux);
    }
}

/// Le plan d'après le journal, `decalage` ajouté à ses instants pour tomber sur la prise. `None` quand le journal ne dit
/// rien des écrans ou nomme un écran qui n'a pas été filmé : le mouvement de l'image décide alors.
pub fn plan_du_journal(passages: &[Passage], decalage: f64, sources: &[Source], duree: f64) -> Option<Vec<Morceau>> {
    if passages.is_empty() {
        return None;
    }
    let mut bascules = Vec::new();
    for p in passages {
        bascules.push((p.t + decalage, source_du_passage(p, sources)?));
    }
    Some(depuis_bascules(&bascules, duree))
}

/// Le plan d'après l'image : seconde par seconde, l'écran qui bouge le plus (au moins `MOUVEMENT_MIN`) prend la main ;
/// quand rien ne bouge, l'écran montré le reste. `mouvements` : celui de chaque source, déjà ramené au temps de la
/// prise (une valeur par dixième de seconde, comme `analyse::mouvement_image`).
pub fn plan_du_mouvement(mouvements: &[Vec<f64>], duree: f64) -> Vec<Morceau> {
    let par_s = IMAGES_PAR_S as usize;
    let secondes = duree.ceil().max(1.0) as usize;
    let mut courant = 0;
    let mut bascules = vec![(0.0, 0)];
    for s in 0..secondes {
        let moyenne = |m: &Vec<f64>| {
            let bout = m.get(s * par_s..((s + 1) * par_s).min(m.len())).unwrap_or(&[]);
            if bout.is_empty() { 0.0 } else { bout.iter().sum::<f64>() / bout.len() as f64 }
        };
        let valeurs: Vec<f64> = mouvements.iter().map(moyenne).collect();
        let Some((meilleur, &v)) = valeurs.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)) else { continue };
        if meilleur != courant && v >= MOUVEMENT_MIN && v > valeurs[courant] {
            courant = meilleur;
            bascules.push((s as f64, courant));
        }
    }
    depuis_bascules(&bascules, duree)
}

/// La taille de la vidéo assemblée : celle du plus grand écran, en nombres pairs.
pub fn taille_sortie(sources: &[Source]) -> (u32, u32) {
    let plus_grand = sources.iter().max_by_key(|s| s.largeur as u64 * s.hauteur as u64);
    plus_grand.map_or((0, 0), |s| (s.largeur - s.largeur % 2, s.hauteur - s.hauteur % 2))
}

/// Où un écran se pose dans la vidéo assemblée : (x, y, échelle), mis à la taille sans déformer, centré, bandes noires
/// autour.
pub fn cadre_dans_sortie(l: f64, h: f64, sortie_l: f64, sortie_h: f64) -> (f64, f64, f64) {
    if l <= 0.0 || h <= 0.0 {
        return (0.0, 0.0, 1.0);
    }
    let k = (sortie_l / l).min(sortie_h / h);
    ((sortie_l - l * k) / 2.0, (sortie_h - h * k) / 2.0, k)
}

/// La commande qui encode un bout, seul (coller un long film en un graphe de filtres le ferait tenir en mémoire) : la
/// source lue de `debut + avance`, sans son, mise à la taille de la sortie, 30 images par seconde.
pub fn commande_morceau(source: &Source, m: &Morceau, sortie_l: u32, sortie_h: u32, sortie: &Path) -> Vec<String> {
    let debut = (m.debut + source.avance).max(0.0);
    let duree = m.fin - m.debut;
    let image = format!(
        "scale={sortie_l}:{sortie_h}:force_original_aspect_ratio=decrease:flags=lanczos,\
         pad={sortie_l}:{sortie_h}:(ow-iw)/2:(oh-ih)/2:color=black,setsar=1,fps=30,format=yuv420p"
    );
    let mut cmd: Vec<String> = ["ffmpeg", "-v", "error", "-y", "-nostats", "-ss"].map(String::from).to_vec();
    cmd.extend([format!("{debut:.3}"), "-t".into(), format!("{duree:.3}"), "-i".into(), source.chemin.to_string_lossy().into_owned()]);
    cmd.extend(["-an", "-vf"].map(String::from));
    cmd.push(image);
    cmd.extend(["-c:v", "libx264", "-crf", "20", "-preset", "veryfast", "-g", "60"].map(String::from));
    cmd.push(sortie.to_string_lossy().into_owned());
    cmd
}

/// LES DEUX ÉCRANS ENSEMBLE, EN OPTION (08/12/2026, `docs/quinze-idees.md`, idée 14). L'écran de la souris reste en
/// entier ; l'autre se pose en bas, dans un coin, au quart de la largeur : du côté où la souris n'est pas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cote {
    Gauche,
    Droite,
}

/// Un bout de la vidéo avec son médaillon : le morceau (l'écran montré en entier), l'écran en médaillon, son côté.
#[derive(Debug, Clone, PartialEq)]
pub struct BoutMedaillon {
    pub morceau: Morceau,
    pub autre: usize,
    pub cote: Cote,
}

/// Le plan découpé selon le côté du médaillon. La souris dans la moitié gauche de l'écran montré le met à droite, et
/// inversement ; un écart de moins de `TENUE` ne le fait pas changer de côté. Sans relevé qui situe la souris : à
/// droite, ou du côté d'avant.
pub fn bouts_avec_medaillon(plan: &[Morceau], releves: &[Releve], instant: f64, sources: &[Source]) -> Vec<BoutMedaillon> {
    let mut bouts = Vec::new();
    let mut cote = Cote::Droite;
    for m in plan {
        let nom = &sources[m.ecran].nom;
        // Les changements de côté dans ce morceau, comme des bascules (0 : à droite, 1 : à gauche).
        let code = |c: Cote| usize::from(c == Cote::Gauche);
        let mut morceaux = vec![Morceau { debut: m.debut, fin: m.fin, ecran: code(cote) }];
        for r in releves {
            let t = r.heure - instant;
            let (Some(souris), Some(sous)) = (r.souris, &r.ecran_souris) else { continue };
            if sous != nom || t >= m.fin {
                continue;
            }
            let Some(rect) = r.rect_de(nom) else { continue };
            let voulu = if souris[0] < rect[0] + rect[2] / 2.0 { Cote::Droite } else { Cote::Gauche };
            let dernier = morceaux.last_mut().expect("jamais vide");
            if t <= dernier.debut {
                dernier.ecran = code(voulu); // un relevé d'avant ce morceau dit le côté de départ
            } else if dernier.ecran != code(voulu) {
                dernier.fin = t;
                morceaux.push(Morceau { debut: t, fin: m.fin, ecran: code(voulu) });
            }
        }
        for b in lisser(morceaux, TENUE) {
            cote = if b.ecran == 1 { Cote::Gauche } else { Cote::Droite };
            bouts.push(BoutMedaillon { morceau: Morceau { debut: b.debut, fin: b.fin, ecran: m.ecran }, autre: (m.ecran + 1) % sources.len(), cote });
        }
    }
    bouts
}

/// Le médaillon dans une sortie de `sortie_l` de large : (sa largeur, la marge), en pixels pairs.
pub fn taille_medaillon(sortie_l: u32) -> (u32, u32) {
    ((sortie_l / 4) / 2 * 2, (sortie_l / 60).max(2) / 2 * 2)
}

/// La commande d'un bout avec médaillon : l'écran montré comme `commande_morceau`, l'autre réduit au quart de la largeur
/// et posé en bas, du côté du bout. S'il finit avant, le médaillon s'efface et la vidéo continue.
pub fn commande_morceau_medaillon(principal: &Source, autre: &Source, b: &BoutMedaillon, sortie_l: u32, sortie_h: u32, sortie: &Path) -> Vec<String> {
    let duree = b.morceau.fin - b.morceau.debut;
    let (largeur, marge) = taille_medaillon(sortie_l);
    let x = match b.cote {
        Cote::Gauche => format!("{marge}"),
        Cote::Droite => format!("main_w-overlay_w-{marge}"),
    };
    let graphe = format!(
        "[0:v]scale={sortie_l}:{sortie_h}:force_original_aspect_ratio=decrease:flags=lanczos,         pad={sortie_l}:{sortie_h}:(ow-iw)/2:(oh-ih)/2:color=black,setsar=1,fps=30[p];         [1:v]scale={largeur}:-2:flags=lanczos,setsar=1,fps=30[m];         [p][m]overlay=x={x}:y=main_h-overlay_h-{marge}:eof_action=pass,format=yuv420p[v]"
    );
    let mut cmd: Vec<String> = ["ffmpeg", "-v", "error", "-y", "-nostats"].map(String::from).to_vec();
    for s in [principal, autre] {
        let debut = (b.morceau.debut + s.avance).max(0.0);
        cmd.extend(["-ss".into(), format!("{debut:.3}"), "-t".into(), format!("{duree:.3}"), "-i".into(), s.chemin.to_string_lossy().into_owned()]);
    }
    cmd.extend(["-filter_complex".into(), graphe, "-map".into(), "[v]".into(), "-an".into()]);
    cmd.extend(["-c:v", "libx264", "-crf", "20", "-preset", "veryfast", "-g", "60"].map(String::from));
    cmd.push(sortie.to_string_lossy().into_owned());
    cmd
}

/// La liste du démuxeur concat d'ffmpeg.
pub fn liste_concat(morceaux: &[PathBuf]) -> String {
    morceaux.iter().map(|p| format!("file '{}'\n", p.to_string_lossy().replace('\'', "'\\''"))).collect()
}

/// La commande qui colle les bouts encodés, sans les réencoder, et y met le son de la prise (celui du premier écran).
pub fn commande_coller(liste: &Path, son: &Path, sortie: &Path) -> Vec<String> {
    let mut cmd: Vec<String> = ["ffmpeg", "-v", "error", "-y", "-nostats", "-f", "concat", "-safe", "0", "-i"].map(String::from).to_vec();
    cmd.push(liste.to_string_lossy().into_owned());
    cmd.push("-i".into());
    cmd.push(son.to_string_lossy().into_owned());
    cmd.extend(["-map", "0:v", "-map", "1:a?", "-c", "copy", "-movflags", "+faststart"].map(String::from));
    cmd.push(sortie.to_string_lossy().into_owned());
    cmd
}

/// Le journal dans le repère de la vidéo assemblée, une ligne JSON par geste comme l'original : l'entête dit la taille
/// de la vidéo ; un geste se garde quand l'écran de sa fenêtre est montré à cet instant, ses coordonnées ramenées là où
/// cet écran se pose (la fenêtre en haut à gauche de son écran, comme pour une prise d'un seul écran) ; un geste fait
/// sur l'écran qu'on ne voit pas s'en va. Les touches, les ateliers et la fin restent : ils ne montrent aucun endroit.
///
/// Avec les relevés de KWin (idée 16), un geste de la fenêtre principale est décalé de la place qu'elle avait à son
/// instant dans l'image de son écran, et cet écran est celui que KWin a vu : les zooms restent justes quand la fenêtre
/// n'est pas agrandie, ou qu'elle bouge pendant la prise. Sans relevé, elle est en haut à gauche de son écran.
pub fn traduire_journal(journal: &Journal, decalage: f64, plan: &[Morceau], sources: &[Source], releves: &[Releve]) -> String {
    let (sortie_l, sortie_h) = taille_sortie(sources);
    let (sl, sh) = (sortie_l as f64, sortie_h as f64);
    let mut entete = journal.entete.clone();
    entete.insert("fenetre".into(), json!({"l": sl, "h": sh, "l_px": sl, "h_px": sh}));
    entete.insert("echelle".into(), json!(1.0));
    entete.insert("position".into(), Value::Null);
    if sources.len() >= 2 {
        entete.insert("deux_ecrans".into(), json!(sources.iter().map(|s| s.nom.clone()).collect::<Vec<_>>()));
    } else {
        entete.insert("ecran_entier".into(), json!(sources.first().map(|s| s.nom.clone())));
    }
    let mut lignes = vec![Value::Object(entete).to_string()];
    // L'écran de chaque fenêtre, tenu à jour au fil des lignes `ecran`.
    let mut ecran_de: Vec<(String, usize)> = Vec::new();
    let tous = passages(journal);
    let mut suivant = 0;
    for e in &journal.evenements {
        let t = nombre(e, "t").unwrap_or(0.0);
        while suivant < tous.len() && tous[suivant].t * 1000.0 <= t {
            let p = &tous[suivant];
            if let Some(i) = source_du_passage(p, sources) {
                ecran_de.retain(|(f, _)| *f != p.fenetre);
                ecran_de.push((p.fenetre.clone(), i));
            }
            suivant += 1;
        }
        let typ = e.get("type").and_then(Value::as_str).unwrap_or("");
        if typ == "taille" {
            continue; // la taille est celle de la vidéo, fixe
        }
        let place = e.get("x").is_some_and(Value::is_number) || e.get("rect").is_some_and(Value::is_array);
        if !place {
            lignes.push(Value::Object(e.clone()).to_string());
            continue;
        }
        let instant = t / 1000.0 + decalage;
        let Some(montre) = plan.iter().find(|m| m.debut <= instant && instant < m.fin).or(plan.last()).map(|m| m.ecran) else {
            continue;
        };
        let fenetre = fenetre_de(e);
        // La place de la fenêtre principale à cet instant, d'après KWin (heure murale du geste).
        let releve = (fenetre == PRINCIPALE).then(|| releve_a(releves, journal.debut + t / 1000.0)).flatten();
        let vu_par_kwin = releve.and_then(|r| r.ecran.as_ref()).and_then(|nom| sources.iter().position(|s| &s.nom == nom));
        // Une fenêtre dont l'écran n'est pas encore connu est sur le premier.
        let son_ecran = vu_par_kwin.or_else(|| ecran_de.iter().find(|(f, _)| *f == fenetre).map(|e| e.1)).unwrap_or(0);
        if son_ecran != montre {
            continue;
        }
        let (cx, cy) = releve.and_then(Releve::coin_dans_l_ecran).unwrap_or((0.0, 0.0));
        let s = &sources[montre];
        let (ox, oy, k) = cadre_dans_sortie(s.largeur as f64, s.hauteur as f64, sl, sh);
        let (ox, oy) = (ox + cx * k, oy + cy * k);
        let mut traduit = e.clone();
        for (nom, o) in [("x", ox), ("y", oy)] {
            if let Some(v) = nombre(e, nom) {
                traduit.insert(nom.into(), json!(o + v * k));
            }
        }
        if let Some(r) = e.get("rect").and_then(Value::as_array)
            && r.len() == 4
            && let Some(r) = r.iter().map(Value::as_f64).collect::<Option<Vec<f64>>>()
        {
            traduit.insert("rect".into(), json!([ox + r[0] * k, oy + r[1] * k, r[2] * k, r[3] * k]));
        }
        traduit.remove("dans");
        lignes.push(Value::Object(traduit).to_string());
    }
    let mut texte = lignes.join("\n");
    texte.push('\n');
    texte
}

/// Le journal traduit, sous `Monteur/` d'un projet rangé, à côté de la vidéo ailleurs : `trouver_journal` regarde là
/// d'abord. Pour l'écrire : `rangement::pour_ecrire`.
pub fn chemin_journal_traduit(video: &Path) -> PathBuf {
    let nom = video.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    crate::rangement::chemin_lu(video, &format!("gestes {nom} deux écrans.jsonl"))
}

/// Le journal traduit d'une prise d'un seul écran filmé en entier (idée 16), avec les autres journaux.
pub fn chemin_journal_ecran_entier(video: &Path) -> PathBuf {
    let nom = video.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    crate::rangement::chemin_lu(video, &format!("gestes {nom} écran entier.jsonl"))
}

/// Le journal d'une prise d'un seul écran filmé en entier, dans le repère de cet écran : les gestes décalés de la place
/// de la fenêtre (`traduire_journal`).
pub fn traduire_ecran_entier(journal: &Journal, decalage: f64, source: &Source, duree: f64, releves: &[Releve]) -> String {
    traduire_journal(journal, decalage, &[Morceau { debut: 0.0, fin: duree.max(0.0), ecran: 0 }], std::slice::from_ref(source), releves)
}

fn lancer(cmd: &[String]) -> Result<Vec<u8>, String> {
    let s = crate::systeme::commande(&cmd[0])
        .args(&cmd[1..])
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|e| format!("{} n'a pas pu être lancé : {e}", cmd[0]))?;
    if s.status.success() {
        Ok(s.stdout)
    } else {
        Err(String::from_utf8_lossy(&s.stderr).lines().last().unwrap_or("ffmpeg a échoué").to_string())
    }
}

/// Le mouvement de l'image de chaque source, ramené au temps de la prise.
fn mouvements(sources: &[Source]) -> Vec<Vec<f64>> {
    sources
        .iter()
        .map(|s| {
            let m = lancer(&crate::analyse::commande_image_grise(&s.chemin)).map(|o| crate::analyse::mouvement_image(&o)).unwrap_or_default();
            let decale = (s.avance * IMAGES_PAR_S).round() as i64;
            if decale >= 0 {
                m.into_iter().skip(decale as usize).collect()
            } else {
                std::iter::repeat_n(0.0, (-decale) as usize).chain(m).collect()
            }
        })
        .collect()
}

/// Ce qui guide le collage, en plus du journal : les relevés de KWin pendant la prise (idée 16), `instant` étant
/// l'heure murale de son début, et l'autre écran montré en médaillon (idée 14).
#[derive(Debug, Clone, Copy, Default)]
pub struct Guides<'a> {
    pub releves: &'a [Releve],
    pub instant: f64,
    pub medaillon: bool,
}

/// Colle la vidéo qui suit la souris dans `sortie`, le son pris à `sources[0]` ; avec un journal, pose à côté d'elle
/// sa traduction (`chemin_journal_traduit`). `decalage` : ce qu'il faut ajouter aux instants du journal pour tomber
/// sur la prise. `releves` : ceux de KWin pendant la prise (idée 16), `instant` étant l'heure murale de son début ; la
/// souris qu'ils ont vue décide d'abord, puis le journal, puis le mouvement de l'image. Rend le plan suivi.
pub fn assembler(sources: &[Source], journal: Option<&Journal>, decalage: f64, duree: f64, sortie: &Path, guides: Guides) -> Result<Vec<Morceau>, String> {
    let Guides { releves, instant, medaillon } = guides;
    if sources.is_empty() || duree <= 0.0 {
        return Err("rien à assembler".into());
    }
    let plan = plan_de_la_souris(releves, instant, sources, duree)
        .or_else(|| journal.and_then(|j| plan_du_journal(&passages(j), decalage, sources, duree)))
        .unwrap_or_else(|| plan_du_mouvement(&mouvements(sources), duree));
    let (l, h) = taille_sortie(sources);
    let travail = sortie.with_extension("morceaux");
    std::fs::create_dir_all(&travail).map_err(|e| format!("{} : {e}", travail.display()))?;
    let resultat = (|| {
        let mut faits = Vec::new();
        if medaillon && sources.len() >= 2 {
            for (i, b) in bouts_avec_medaillon(&plan, releves, instant, sources).iter().enumerate() {
                let bout = travail.join(format!("{i:04}.mp4"));
                lancer(&commande_morceau_medaillon(&sources[b.morceau.ecran], &sources[b.autre], b, l, h, &bout))?;
                faits.push(bout);
            }
        } else {
            for (i, m) in plan.iter().enumerate() {
                let bout = travail.join(format!("{i:04}.mp4"));
                lancer(&commande_morceau(&sources[m.ecran], m, l, h, &bout))?;
                faits.push(bout);
            }
        }
        let liste = travail.join("liste.txt");
        std::fs::write(&liste, liste_concat(&faits)).map_err(|e| e.to_string())?;
        lancer(&commande_coller(&liste, &sources[0].chemin, sortie))?;
        if let Some(j) = journal {
            let traduit = crate::rangement::pour_ecrire(sortie, &chemin_journal_traduit(sortie));
            std::fs::write(&traduit, traduire_journal(j, decalage, &plan, sources, releves)).map_err(|e| format!("{} : {e}", traduit.display()))?;
        }
        Ok(())
    })();
    let _ = std::fs::remove_dir_all(&travail);
    resultat.map(|()| plan)
}

/// L'ÉCRAN ENTIER, ET LA PLACE DE LA FENÊTRE NOTÉE (08/12/2026, `docs/quinze-idees.md`, idée 16, étape Q ; Christophe :
/// « parfois je dois passer sous le navigateur […] Mais du coup, ça se voit pas »). Filmer VerdierCAM filme l'écran
/// entier où il est ; pendant la prise, toutes les demi-secondes, KWin dit où sont sa fenêtre et la souris. Chaque
/// relevé est une ligne de `place <prise>.jsonl`, à côté de la prise.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Releve {
    /// Heure murale (s depuis 1970).
    pub heure: f64,
    /// La zone cliente de la fenêtre principale de VerdierCAM, en points du bureau (x, y, largeur, hauteur) ; `None` :
    /// pas trouvée.
    pub fenetre: Option<[f64; 4]>,
    pub plein: bool,
    /// L'écran de la fenêtre : son nom, sa place en points du bureau, ses pixels par point.
    pub ecran: Option<String>,
    pub ecran_rect: Option<[f64; 4]>,
    pub echelle: f64,
    /// La souris, en points du bureau, et l'écran où elle est.
    pub souris: Option<[f64; 2]>,
    pub ecran_souris: Option<String>,
    /// Chaque écran du bureau : son nom et sa place en points (idée 14 : de quel côté de son écran est la souris).
    pub ecrans: Vec<(String, [f64; 4])>,
    /// Chaque fenêtre principale de VerdierCAM ouverte : son processus et son titre (10/12/2026 : plusieurs
    /// VerdierCAM, dire lequel choisir dans la boîte de KDE). Pas noté dans le fichier `place`.
    pub fenetres_verdiercam: Vec<(u32, String)>,
}

fn quatre(v: Option<&Value>) -> Option<[f64; 4]> {
    let a = v?.as_array()?;
    let n: Vec<f64> = a.iter().map(Value::as_f64).collect::<Option<_>>()?;
    let [x, y, l, h] = n.as_slice() else { return None };
    [*x, *y, *l, *h].iter().all(|v| v.is_finite()).then_some([*x, *y, *l, *h])
}

impl Releve {
    /// Un relevé lu en JSON (la réponse du script de KWin, ou une ligne du fichier `place`). `heure` : celle du
    /// relevé quand la ligne ne la porte pas.
    pub fn lire(texte: &str, heure: f64) -> Option<Self> {
        let Ok(Value::Object(o)) = serde_json::from_str::<Value>(texte) else { return None };
        let chaine = |nom: &str| o.get(nom).and_then(Value::as_str).filter(|s| !s.is_empty() && *s != "-").map(str::to_string);
        let souris = o.get("souris").and_then(Value::as_array).and_then(|a| Some([a.first()?.as_f64()?, a.get(1)?.as_f64()?]));
        Some(Self {
            heure: o.get("heure").and_then(Value::as_f64).unwrap_or(heure),
            fenetre: quatre(o.get("fenetre")).filter(|f| f[2] >= 16.0 && f[3] >= 16.0),
            plein: o.get("plein").and_then(Value::as_bool).unwrap_or(false),
            ecran: chaine("ecran"),
            ecran_rect: quatre(o.get("ecran_rect")),
            echelle: o.get("echelle").and_then(Value::as_f64).filter(|e| e.is_finite() && *e > 0.0).unwrap_or(1.0),
            souris,
            ecran_souris: chaine("ecran_souris"),
            ecrans: o
                .get("ecrans")
                .and_then(Value::as_array)
                .map(|l| {
                    l.iter()
                        .filter_map(|e| {
                            let a = e.as_array()?;
                            let nom = a.first()?.as_str()?.to_string();
                            Some((nom, quatre(Some(&Value::Array(a[1..].to_vec())))?))
                        })
                        .collect()
                })
                .unwrap_or_default(),
            fenetres_verdiercam: o
                .get("verdiercams")
                .and_then(Value::as_array)
                .map(|l| {
                    l.iter()
                        .filter_map(|e| {
                            let a = e.as_array()?;
                            Some((u32::try_from(a.first()?.as_u64()?).ok()?, a.get(1)?.as_str()?.to_string()))
                        })
                        .collect()
                })
                .unwrap_or_default(),
        })
    }

    /// La ligne du fichier `place`.
    pub fn ligne(&self) -> String {
        json!({
            "heure": self.heure,
            "fenetre": self.fenetre,
            "plein": self.plein,
            "ecran": self.ecran,
            "ecran_rect": self.ecran_rect,
            "echelle": self.echelle,
            "souris": self.souris,
            "ecran_souris": self.ecran_souris,
            "ecrans": self.ecrans.iter().map(|(n, r)| json!([n, r[0], r[1], r[2], r[3]])).collect::<Vec<_>>(),
        })
        .to_string()
    }

    /// La place, en points du bureau, de l'écran nommé.
    pub fn rect_de(&self, nom: &str) -> Option<[f64; 4]> {
        self.ecrans.iter().find(|(n, _)| n == nom).map(|e| e.1).or(self.ecran_rect.filter(|_| self.ecran.as_deref() == Some(nom)))
    }

    /// Où le coin de la zone cliente de la fenêtre tombe dans l'image de son écran, en pixels.
    pub fn coin_dans_l_ecran(&self) -> Option<(f64, f64)> {
        let (f, e) = (self.fenetre?, self.ecran_rect?);
        Some(((f[0] - e[0]) * self.echelle, (f[1] - e[1]) * self.echelle))
    }
}

/// Les relevés d'un fichier `place`, dans l'ordre du temps ; une ligne abîmée est sautée.
pub fn lire_releves(texte: &str) -> Vec<Releve> {
    let mut r: Vec<Releve> = texte.lines().filter_map(|l| Releve::lire(l, f64::NAN)).filter(|r| r.heure.is_finite()).collect();
    r.sort_by(|a, b| a.heure.total_cmp(&b.heure));
    r
}

/// Le relevé en cours à l'heure `heure` : le dernier fait avant, sinon le premier.
fn releve_a(releves: &[Releve], heure: f64) -> Option<&Releve> {
    let i = releves.partition_point(|r| r.heure <= heure);
    releves.get(i.saturating_sub(1))
}

/// Le fichier des relevés d'une prise, avec ses journaux.
pub fn chemin_place(video: &Path) -> PathBuf {
    let nom = video.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    crate::rangement::chemin_lu(video, &format!("place {nom}.jsonl"))
}

/// Le plan d'après la souris que KWin a vue, même hors de VerdierCAM. `instant` : l'heure murale de la prise à 0.
/// `None` quand aucun relevé ne dit l'écran de la souris, ou qu'il nomme un écran qui n'a pas été filmé.
pub fn plan_de_la_souris(releves: &[Releve], instant: f64, sources: &[Source], duree: f64) -> Option<Vec<Morceau>> {
    let mut bascules: Vec<(f64, usize)> = Vec::new();
    for r in releves {
        let Some(nom) = &r.ecran_souris else { continue };
        let i = sources.iter().position(|s| &s.nom == nom)?;
        if bascules.last().is_none_or(|b| b.1 != i) {
            bascules.push((r.heure - instant, i));
        }
    }
    (!bascules.is_empty()).then(|| depuis_bascules(&bascules, duree))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(debut: f64, fin: f64, ecran: usize) -> Morceau {
        Morceau { debut, fin, ecran }
    }

    fn source(nom: &str, l: u32, h: u32) -> Source {
        Source { nom: nom.into(), chemin: PathBuf::from(format!("{nom}.mp4")), largeur: l, hauteur: h, avance: 0.0 }
    }

    #[test]
    fn un_passage_court_ne_fait_pas_basculer() {
        // 0–10 sur 0, un aller-retour d'une seconde sur 1, puis 1 pour de bon.
        let plan = lisser(vec![m(0.0, 10.0, 0), m(10.0, 11.0, 1), m(11.0, 15.0, 0), m(15.0, 30.0, 1)], TENUE);
        assert_eq!(plan, vec![m(0.0, 15.0, 0), m(15.0, 30.0, 1)]);
    }

    #[test]
    fn un_premier_bout_court_va_au_suivant() {
        assert_eq!(lisser(vec![m(0.0, 0.5, 1), m(0.5, 9.0, 0)], TENUE), vec![m(0.0, 9.0, 0)]);
    }

    #[test]
    fn le_plan_suit_les_lignes_ecran() {
        let sources = [source("DP-1", 1920, 1200), source("HDMI-A-1", 1920, 1080)];
        let p = |t: f64, fenetre: &str, nom: &str| Passage { t, fenetre: fenetre.into(), ecran: Some(nom.into()), taille: None };
        let passages = [p(0.0, "principale", "DP-1"), p(12.0, "a_cote", "HDMI-A-1"), p(20.0, "principale", "DP-1")];
        // Le journal a commencé 1 s avant la prise : ses instants tombent 1 s plus tôt dans la vidéo.
        let plan = plan_du_journal(&passages, -1.0, &sources, 40.0).unwrap();
        assert_eq!(plan, vec![m(0.0, 11.0, 0), m(11.0, 19.0, 1), m(19.0, 40.0, 0)]);
        // Un écran qui n'a pas été filmé : c'est l'image qui décidera.
        let inconnu = [p(0.0, "principale", "DVI-1")];
        assert_eq!(plan_du_journal(&inconnu, 0.0, &sources, 40.0), None);
        // Sans nom, la taille le retrouve quand elle n'est qu'à un écran.
        let sans_nom = [Passage { t: 0.0, fenetre: "a_cote".into(), ecran: None, taille: Some((1920.0, 1080.0)) }];
        assert_eq!(plan_du_journal(&sans_nom, 0.0, &sources, 5.0), Some(vec![m(0.0, 5.0, 1)]));
    }

    #[test]
    fn sans_journal_l_ecran_qui_bouge() {
        // 10 s : l'écran 1 bouge de 3 à 7 s seulement, l'écran 0 un peu tout le temps : il reprend la main à 7 s.
        let n = 100;
        let e0 = vec![0.5; n];
        let e1: Vec<f64> = (0..n).map(|i| if (30..70).contains(&i) { 4.0 } else { 0.0 }).collect();
        assert_eq!(plan_du_mouvement(&[e0, e1], 10.0), vec![m(0.0, 3.0, 0), m(3.0, 7.0, 1), m(7.0, 10.0, 0)]);
        // Rien ne bouge assez : le premier écran reste.
        assert_eq!(plan_du_mouvement(&[vec![0.1; n], vec![0.2; n]], 10.0), vec![m(0.0, 10.0, 0)]);
    }

    #[test]
    fn un_ecran_plus_petit_se_centre() {
        assert_eq!(cadre_dans_sortie(1920.0, 1080.0, 1920.0, 1200.0), (0.0, 60.0, 1.0));
        let (x, y, k) = cadre_dans_sortie(1280.0, 1024.0, 1920.0, 1200.0);
        assert!((k - 1200.0 / 1024.0).abs() < 1e-9 && y == 0.0 && (x - (1920.0 - 1280.0 * k) / 2.0).abs() < 1e-9);
    }

    #[test]
    fn le_journal_traduit() {
        let lignes = [
            r#"{"type":"entete","format":1,"debut_ms":1000,"fenetre":{"l":1600,"h":1000,"l_px":1600,"h_px":1000},"echelle":1.0,"position":null,"video":false}"#,
            r#"{"t":0,"type":"ecran","fenetre":"principale","nom":"DP-1"}"#,
            r#"{"t":100,"type":"ecran","fenetre":"a_cote","nom":"HDMI-A-1"}"#,
            r#"{"t":1000,"type":"clic","bouton":"gauche","x":100,"y":50,"libelle":"Rapides G0","rect":[90,40,20,20]}"#,
            r#"{"t":5000,"type":"clic","bouton":"gauche","x":10,"y":20,"dans":"a_cote"}"#,
            r#"{"t":5100,"type":"touche","touche":"Ctrl+S"}"#,
            r#"{"t":5200,"type":"souris","x":300,"y":300}"#,
            r#"{"t":6000,"type":"taille","l_px":1700,"h_px":1000}"#,
        ];
        let dossier = std::env::temp_dir().join(format!("monteur-ecrans-{}", std::process::id()));
        std::fs::create_dir_all(&dossier).unwrap();
        let chemin = dossier.join("gestes essai.jsonl");
        std::fs::write(&chemin, lignes.join("\n")).unwrap();
        let j = Journal::lire(&chemin).unwrap();
        let _ = std::fs::remove_dir_all(&dossier);
        let sources = [source("DP-1", 1920, 1200), source("HDMI-A-1", 1920, 1080)];
        let plan = vec![m(0.0, 4.0, 0), m(4.0, 10.0, 1)];
        let texte = traduire_journal(&j, 0.0, &plan, &sources, &[]);
        let l: Vec<Map<String, Value>> = texte.lines().map(|l| serde_json::from_str(l).unwrap()).collect();
        assert_eq!(l[0]["fenetre"]["l_px"], json!(1920.0));
        assert_eq!(l[0]["fenetre"]["h_px"], json!(1200.0));
        let clics: Vec<&Map<String, Value>> = l.iter().filter(|e| e["type"] == "clic").collect();
        assert_eq!(clics.len(), 2);
        // Le premier, dans la principale sur l'écran montré : tel quel.
        assert_eq!((clics[0]["x"].as_f64(), clics[0]["y"].as_f64()), (Some(100.0), Some(50.0)));
        // Le second, dans la 3D à côté sur le 1920 × 1080 centré en hauteur : 60 px plus bas, sans « dans ».
        assert_eq!((clics[1]["x"].as_f64(), clics[1]["y"].as_f64()), (Some(10.0), Some(80.0)));
        assert!(clics[1].get("dans").is_none());
        // La touche reste ; la souris dans la principale, écran caché à 5,2 s, s'en va ; la taille aussi.
        assert!(l.iter().any(|e| e["type"] == "touche"));
        assert!(!l.iter().any(|e| e["type"] == "souris" || e["type"] == "taille"));
    }

    /// Un journal fabriqué : débuté à l'heure murale `debut`, les lignes en JSON.
    fn journal(debut: f64, lignes: &[&str]) -> Journal {
        let mut entete = Map::new();
        entete.insert("type".into(), json!("entete"));
        entete.insert("debut_ms".into(), json!(debut * 1000.0));
        entete.insert("fenetre".into(), json!({"l": 1000, "h": 700, "l_px": 1000, "h_px": 700}));
        let evenements = lignes.iter().map(|l| serde_json::from_str::<Map<String, Value>>(l).unwrap()).collect();
        Journal { chemin: PathBuf::from("gestes essai.jsonl"), entete, evenements, debut }
    }

    fn releve(heure: f64, texte: &str) -> Releve {
        Releve::lire(texte, heure).unwrap()
    }

    /// L'ÉCRAN ENTIER (idée 16) : la fenêtre de VerdierCAM, pas agrandie, bouge pendant la prise ; ses gestes tombent là
    /// où elle était à leur instant, dans l'image de l'écran entier. À 150 %, les points de KWin deviennent des pixels ;
    /// un écran posé à droite d'un autre se compte depuis son propre coin.
    #[test]
    fn les_gestes_suivent_la_place_de_la_fenetre() {
        let j = journal(
            1000.0,
            &[
                r#"{"t":1000,"type":"clic","bouton":"gauche","x":10,"y":20,"rect":[0,0,40,30]}"#,
                r#"{"t":6000,"type":"clic","bouton":"gauche","x":10,"y":20}"#,
                r#"{"t":6500,"type":"touche","touche":"Ctrl+S"}"#,
            ],
        );
        let releves = vec![
            releve(1000.5, r#"{"fenetre":[0,0,1000,700],"ecran":"DP-1","ecran_rect":[0,0,1920,1080],"echelle":1}"#),
            releve(1005.0, r#"{"fenetre":[300,200,1000,700],"ecran":"DP-1","ecran_rect":[0,0,1920,1080],"echelle":1}"#),
        ];
        let ecran = source("DP-1", 1920, 1080);
        let lignes = |texte: String| -> Vec<Map<String, Value>> { texte.lines().map(|l| serde_json::from_str(l).unwrap()).collect() };
        let l = lignes(traduire_ecran_entier(&j, 0.0, &ecran, 10.0, &releves));
        assert_eq!(l[0]["fenetre"]["l_px"], json!(1920.0), "l'entête dit l'écran entier");
        let clics: Vec<_> = l.iter().filter(|e| e["type"] == "clic").collect();
        // À 1 s, la fenêtre est en haut à gauche : tel quel. Le premier relevé, fait juste après, vaut aussi avant lui.
        assert_eq!((clics[0]["x"].as_f64(), clics[0]["y"].as_f64()), (Some(10.0), Some(20.0)));
        assert_eq!(clics[0]["rect"], json!([0.0, 0.0, 40.0, 30.0]));
        // À 6 s, elle a été déplacée de (300, 200) : le clic suit.
        assert_eq!((clics[1]["x"].as_f64(), clics[1]["y"].as_f64()), (Some(310.0), Some(220.0)));
        assert!(l.iter().any(|e| e["type"] == "touche"), "la touche reste");

        // L'écran de droite, à 150 % : la fenêtre à (2020, 100) en points du bureau, l'écran à (1920, 0).
        let releves = vec![releve(1000.0, r#"{"fenetre":[2020,100,800,600],"ecran":"DP-2","ecran_rect":[1920,0,1280,720],"echelle":1.5}"#)];
        let l = lignes(traduire_ecran_entier(&j, 0.0, &source("DP-2", 1920, 1080), 10.0, &releves));
        let clic = l.iter().find(|e| e["type"] == "clic").unwrap();
        assert_eq!((clic["x"].as_f64(), clic["y"].as_f64()), (Some(160.0), Some(170.0)));
    }

    /// Avec deux écrans, la vidéo suit la souris que KWin a vue, même quand elle sort de VerdierCAM (le navigateur sur
    /// l'autre écran) ; un écart de moins de `TENUE` ne fait pas basculer. Un écran que l'enregistreur n'a pas filmé : on
    /// laisse le journal décider.
    #[test]
    fn la_souris_fait_basculer_hors_de_verdiercam() {
        let sources = [source("DP-1", 1920, 1080), source("DP-2", 1920, 1080)];
        let s = |heure: f64, ecran: &str| releve(heure, &format!(r#"{{"souris":[0,0],"ecran_souris":"{ecran}"}}"#));
        let releves = vec![s(99.0, "DP-1"), s(100.5, "DP-1"), s(103.0, "DP-2"), s(103.5, "DP-2"), s(106.0, "DP-1"), s(106.5, "DP-2"), s(107.0, "DP-2")];
        assert_eq!(plan_de_la_souris(&releves, 100.0, &sources, 10.0), Some(vec![m(0.0, 3.0, 0), m(3.0, 10.0, 1)]));
        assert_eq!(plan_de_la_souris(&[s(101.0, "HDMI-A-1")], 100.0, &sources, 10.0), None);
        assert_eq!(plan_de_la_souris(&[releve(101.0, r#"{"fenetre":[0,0,800,600]}"#)], 100.0, &sources, 10.0), None);
    }

    /// Le fichier `place` : une ligne par relevé, relue telle quelle ; une ligne abîmée (le Monteur arrêté au milieu
    /// d'une écriture) est sautée, l'ordre du temps rétabli.
    #[test]
    fn les_releves_s_ecrivent_et_se_relisent() {
        let r = releve(12.5, r#"{"fenetre":[10,20,800,600],"plein":false,"ecran":"DP-1","ecran_rect":[0,0,1920,1080],"echelle":1.25,"souris":[5,6],"ecran_souris":"DP-1"}"#);
        let autre = Releve { heure: 11.0, fenetre: None, ..r.clone() };
        let texte = format!("{}\n{{\"heure\":13,\"fen\n{}\n", r.ligne(), autre.ligne());
        assert_eq!(lire_releves(&texte), vec![autre, r.clone()]);
        assert_eq!(r.coin_dans_l_ecran(), Some((12.5, 25.0)));
        assert_eq!(chemin_place(Path::new("/x/2026-12-08 10-00-00.mp4")), PathBuf::from("/x/place 2026-12-08 10-00-00.jsonl"));
        // Une fenêtre de moins de 16 points (réduite) ne compte pas.
        assert_eq!(releve(0.0, r#"{"fenetre":[0,0,4,4]}"#).fenetre, None);
    }

    /// LES DEUX ÉCRANS ENSEMBLE (idée 14) : le médaillon va du côté où la souris n'est pas, sans changer de côté pour un
    /// écart de moins de `TENUE` ; la souris sur l'autre écran ne le fait pas bouger.
    #[test]
    fn le_medaillon_va_ou_la_souris_n_est_pas() {
        let sources = [source("DP-1", 1920, 1080), source("DP-2", 1920, 1080)];
        let s = |heure: f64, x: f64, ecran: &str| {
            releve(heure, &format!(r#"{{"souris":[{x},500],"ecran_souris":"{ecran}","ecrans":[["DP-1",0,0,1920,1080],["DP-2",1920,0,1920,1080]]}}"#))
        };
        let releves = vec![s(99.0, 300.0, "DP-1"), s(104.0, 1500.0, "DP-1"), s(106.0, 200.0, "DP-1"), s(106.5, 1500.0, "DP-1"), s(108.0, 2100.0, "DP-2")];
        let bouts = bouts_avec_medaillon(&[m(0.0, 10.0, 0)], &releves, 100.0, &sources);
        let vus: Vec<(f64, f64, usize, Cote)> = bouts.iter().map(|b| (b.morceau.debut, b.morceau.fin, b.autre, b.cote)).collect();
        assert_eq!(vus, vec![(0.0, 4.0, 1, Cote::Droite), (4.0, 10.0, 1, Cote::Gauche)]);
        // Sans relevé : à droite. L'écran montré change, le médaillon montre l'autre.
        let bouts = bouts_avec_medaillon(&[m(0.0, 5.0, 0), m(5.0, 9.0, 1)], &[], 0.0, &sources);
        assert_eq!(bouts.iter().map(|b| (b.autre, b.cote)).collect::<Vec<_>>(), vec![(1, Cote::Droite), (0, Cote::Droite)]);
        assert_eq!(taille_medaillon(1920), (480, 32));
    }

    /// Chaque fenêtre de VerdierCAM, son processus et son titre (10/12/2026, plusieurs VerdierCAM) ; absent, rien.
    #[test]
    fn les_fenetres_de_verdiercam_se_lisent() {
        let r = releve(1.0, r#"{"souris":[1,1],"verdiercams":[[2198821,"VerdierCAM"],[2531505,"porte.vcam — VerdierCAM"],["x","y"]]}"#);
        assert_eq!(r.fenetres_verdiercam, [(2198821, "VerdierCAM".to_string()), (2531505, "porte.vcam — VerdierCAM".to_string())]);
        assert!(releve(1.0, r#"{"souris":[1,1]}"#).fenetres_verdiercam.is_empty());
    }
}

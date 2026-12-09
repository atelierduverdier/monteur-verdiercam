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
pub fn traduire_journal(journal: &Journal, decalage: f64, plan: &[Morceau], sources: &[Source]) -> String {
    let (sortie_l, sortie_h) = taille_sortie(sources);
    let (sl, sh) = (sortie_l as f64, sortie_h as f64);
    let mut entete = journal.entete.clone();
    entete.insert("fenetre".into(), json!({"l": sl, "h": sh, "l_px": sl, "h_px": sh}));
    entete.insert("echelle".into(), json!(1.0));
    entete.insert("position".into(), Value::Null);
    entete.insert("deux_ecrans".into(), json!(sources.iter().map(|s| s.nom.clone()).collect::<Vec<_>>()));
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
        // Une fenêtre dont l'écran n'est pas encore connu est sur le premier.
        let son_ecran = ecran_de.iter().find(|(f, _)| *f == fenetre).map_or(0, |e| e.1);
        if son_ecran != montre {
            continue;
        }
        let s = &sources[montre];
        let (ox, oy, k) = cadre_dans_sortie(s.largeur as f64, s.hauteur as f64, sl, sh);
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

/// Le nom du journal traduit, à côté de la vidéo : `trouver_journal` regarde là d'abord.
pub fn chemin_journal_traduit(video: &Path) -> PathBuf {
    let nom = video.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    video.with_file_name(format!("gestes {nom} deux écrans.jsonl"))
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

/// Colle la vidéo qui suit la souris dans `sortie`, le son pris à `sources[0]` ; avec un journal, pose à côté d'elle
/// sa traduction (`chemin_journal_traduit`). `decalage` : ce qu'il faut ajouter aux instants du journal pour tomber
/// sur la prise. Rend le plan suivi.
pub fn assembler(sources: &[Source], journal: Option<&Journal>, decalage: f64, duree: f64, sortie: &Path) -> Result<Vec<Morceau>, String> {
    if sources.is_empty() || duree <= 0.0 {
        return Err("rien à assembler".into());
    }
    let plan = journal
        .and_then(|j| plan_du_journal(&passages(j), decalage, sources, duree))
        .unwrap_or_else(|| plan_du_mouvement(&mouvements(sources), duree));
    let (l, h) = taille_sortie(sources);
    let travail = sortie.with_extension("morceaux");
    std::fs::create_dir_all(&travail).map_err(|e| format!("{} : {e}", travail.display()))?;
    let resultat = (|| {
        let mut faits = Vec::new();
        for (i, m) in plan.iter().enumerate() {
            let bout = travail.join(format!("{i:04}.mp4"));
            lancer(&commande_morceau(&sources[m.ecran], m, l, h, &bout))?;
            faits.push(bout);
        }
        let liste = travail.join("liste.txt");
        std::fs::write(&liste, liste_concat(&faits)).map_err(|e| e.to_string())?;
        lancer(&commande_coller(&liste, &sources[0].chemin, sortie))?;
        if let Some(j) = journal {
            let traduit = chemin_journal_traduit(sortie);
            std::fs::write(&traduit, traduire_journal(j, decalage, &plan, sources)).map_err(|e| format!("{} : {e}", traduit.display()))?;
        }
        Ok(())
    })();
    let _ = std::fs::remove_dir_all(&travail);
    resultat.map(|()| plan)
}

/// LA PLACE DE LA FENÊTRE DE VERDIERCAM (07/12/2026, `docs/quinze-idees.md`, idée 2 : « plus jamais la boîte de KDE »).
/// KWin la donne (un petit script, `appli/src/place_kwin.rs`) en une ligne : `x y largeur hauteur plein écran échelle`,
/// en points du bureau ; l'enregistreur filme alors cette zone de l'écran, sans portail.
#[derive(Debug, Clone, PartialEq)]
pub struct PlaceFenetre {
    pub x: f64,
    pub y: f64,
    pub largeur: f64,
    pub hauteur: f64,
    /// En plein écran, on filme l'écran entier.
    pub plein: bool,
    /// Le nom de l'écran (`DP-1`), tel que l'enregistreur le connaît.
    pub ecran: String,
    /// Pixels par point de cet écran.
    pub echelle: f64,
}

/// Lit la ligne du script de KWin ; `None` si elle est illisible ou la fenêtre vide.
pub fn lire_place(texte: &str) -> Option<PlaceFenetre> {
    let m: Vec<&str> = texte.split_whitespace().collect();
    let [x, y, l, h, plein, ecran, echelle] = m.as_slice() else { return None };
    let n = |t: &str| t.parse::<f64>().ok().filter(|v| v.is_finite());
    let place = PlaceFenetre {
        x: n(x)?,
        y: n(y)?,
        largeur: n(l)?,
        hauteur: n(h)?,
        plein: *plein == "1",
        ecran: (*ecran).to_string(),
        echelle: n(echelle).filter(|e| *e > 0.0).unwrap_or(1.0),
    };
    (place.largeur >= 16.0 && place.hauteur >= 16.0).then_some(place)
}

/// Ce que l'enregistreur filme : `("region", Some("LxH+X+Y"))` pour la fenêtre, en pixels réels et en tailles paires
/// (le codeur les veut ainsi) ; `(écran, None)` en plein écran.
pub fn cible_enregistreur(p: &PlaceFenetre) -> (String, Option<String>) {
    if p.plein {
        return (p.ecran.clone(), None);
    }
    let px = |v: f64| (v * p.echelle).round() as i64;
    let paire = |v: f64| (px(v) / 2 * 2).max(2);
    ("region".into(), Some(format!("{}x{}+{}+{}", paire(p.largeur), paire(p.hauteur), px(p.x), px(p.y))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_place_de_la_fenetre_devient_une_zone() {
        let p = lire_place("10 40 1910 1130 0 DP-1 1").unwrap();
        assert_eq!(cible_enregistreur(&p), ("region".into(), Some("1910x1130+10+40".into())));
        // Une taille impaire devient paire ; à 150 %, les points deviennent des pixels.
        let p = lire_place("0 0 1001 667 0 DP-2 1.5").unwrap();
        assert_eq!(cible_enregistreur(&p), ("region".into(), Some("1502x1000+0+0".into())));
        // Plein écran : l'écran entier, par son nom.
        assert_eq!(cible_enregistreur(&lire_place("0 0 1920 1200 1 DP-1 1").unwrap()), ("DP-1".into(), None));
        // Illisible, ou une fenêtre vide : rien.
        assert_eq!(lire_place(""), None);
        assert_eq!(lire_place("0 0 0 0 0 DP-1 1"), None);
        assert_eq!(lire_place("a b c d 0 DP-1 1"), None);
    }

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
        let texte = traduire_journal(&j, 0.0, &plan, &sources);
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
}

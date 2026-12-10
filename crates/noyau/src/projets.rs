//! Un dossier par projet (Christophe, 05/11/2026 : « que chaque projet ait son dossier, afin de pas
//! tout mélanger ») : `~/Vidéos/Projets/<nom>/` tient la prise, son montage, ses vignettes, ses
//! sous-titres et les vidéos qu'on y importe. La prise y est déplacée, pas copiée.
//!
//! UNE VIDÉO, UN DOSSIER (10/12/2026, `docs/chantiers/une-video-un-dossier.md`) : un projet créé
//! désormais est RANGÉ (`rangement`) : chaque fichier y a sa place, dans des sous-dossiers. Une prise
//! neuve de Copies d'écran devient un projet d'elle-même au premier « Préparer le montage »
//! (`a_ranger_d_office`), sous la date de la prise. Le Monteur 1 n'est plus suivi pour ces projets.

use std::path::{Path, PathBuf};

use crate::Erreur;
use crate::fiches::Fiches;
use crate::videos;

/// Les vidéos importées ont leur sous-dossier : elles ne sont pas des prises de la liste.
pub const IMPORTS: &str = "Vidéos importées";

pub fn racine() -> PathBuf {
    // Sous Linux, `~/VerdierCAM/Vidéos/Montages` depuis le 10/12/2026 (`dossiers_verdiercam`).
    if cfg!(windows) { crate::systeme::videos().join("Projets") } else { crate::systeme::videos_verdiercam().join("Montages") }
}

/// Un nom de dossier sûr d'après ce qu'on a tapé ; `None` s'il n'en reste rien.
pub fn nom_de_projet(texte: &str) -> Option<String> {
    let propre: String = texte.chars().map(|c| if c == '/' || c.is_control() { ' ' } else { c }).collect();
    let propre = propre.split_whitespace().collect::<Vec<_>>().join(" ");
    let propre = propre.trim_start_matches('.').trim().to_string();
    (!propre.is_empty()).then_some(propre)
}

/// Les projets, le plus récemment touché d'abord.
pub fn lister(racine: &Path) -> Vec<PathBuf> {
    let Ok(entrees) = std::fs::read_dir(racine) else { return Vec::new() };
    let mut p: Vec<PathBuf> = entrees
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_dir() && !p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.')))
        .collect();
    let date = |p: &PathBuf| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    p.sort_by_key(|x| std::cmp::Reverse(date(x)));
    p
}

/// Déplace la prise, ce qui l'accompagne et sa fiche dans le projet `nom`, créé s'il n'existe pas.
/// Rend le nouveau chemin de la vidéo. Rien n'est écrasé (`videos::deplacer`). Un projet neuf (ou un
/// dossier vide) est rangé ; un projet d'avant, qui tient déjà des fichiers, reste à plat.
pub fn ranger_dans_un_projet(
    fiches: &mut Fiches,
    chemin_fiches: &Path,
    video: &Path,
    racine: &Path,
    nom: &str,
) -> Result<PathBuf, Erreur> {
    let nom = nom_de_projet(nom).ok_or_else(|| Erreur("Ce nom de projet est vide.".into()))?;
    let dossier = racine.join(nom);
    creer_si_neuf(&dossier)?;
    videos::deplacer(fiches, chemin_fiches, video, &dossier)
}

/// Un projet neuf, ou un dossier vide : créé, rangé (son `Monteur/`). Un dossier qui tient déjà
/// quelque chose n'est pas touché.
pub fn creer_si_neuf(dossier: &Path) -> Result<(), Erreur> {
    let vide = std::fs::read_dir(dossier).map_or(true, |mut e| e.next().is_none());
    if vide {
        std::fs::create_dir_all(dossier.join(crate::rangement::MONTEUR)).map_err(|e| Erreur(format!("{} : {e}", dossier.display())))?;
    }
    Ok(())
}

/// Le nom qu'une prise donne à son projet : sa date, puis le titre s'il est écrit (« 2026-12-09
/// Gnome recto verso ») ; sans titre, la date et l'heure (« 2026-12-09 14-40 »). La date est celle du
/// nom de la prise (OBS, le Monteur), sinon celle du fichier.
pub fn nom_d_office(video: &Path, titre: &str) -> String {
    use chrono::{Local, TimeZone};
    let stem = video.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let (jour, heure) = match crate::journal::date_du_nom(&stem) {
        Some((a, m, j, h, mi, _)) => (format!("{a:04}-{m:02}-{j:02}"), format!("{h:02}-{mi:02}")),
        None => {
            let t = std::fs::metadata(video).and_then(|m| m.modified()).ok();
            let d = t.and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).and_then(|d| Local.timestamp_opt(d.as_secs() as i64, 0).earliest());
            d.map_or_else(|| ("prise".into(), stem.clone()), |d| (d.format("%Y-%m-%d").to_string(), d.format("%H-%M").to_string()))
        }
    };
    let titre = titre.replace(['\\', ':', '*', '?', '"', '<', '>', '|'], " ");
    match nom_de_projet(&titre) {
        Some(t) => format!("{jour} {t}"),
        None => nom_de_projet(&format!("{jour} {heure}")).unwrap_or(jour),
    }
}

/// Un nom pas encore pris dans `racine` : `nom`, sinon « nom (2) », « nom (3) »…
pub fn nom_libre(racine: &Path, nom: &str) -> String {
    (1..)
        .map(|i| if i == 1 { nom.to_string() } else { format!("{nom} ({i})") })
        .find(|n| !racine.join(n).exists())
        .expect("un nom finit par être libre")
}

/// Une prise neuve : rien n'en a encore été fait (ni vignette, ni description, ni rendu, ni montage
/// travaillé). Sa webcam, son montage d'arrivée (la webcam calée) et ses journaux ne comptent pas.
pub fn prise_neuve(video: &Path) -> bool {
    use crate::rangement::Place;
    let travaillee = videos::fichiers_lies_et_places(video).iter().any(|(_, p)| matches!(p, Place::YouTube | Place::Reels | Place::Brouillons));
    if travaillee {
        return false;
    }
    let chemin = videos::chemin_derive(video, crate::SUFFIXE_PROJET);
    match crate::montage::Montage::lire(&chemin) {
        Some(m) => m.zooms.is_empty() && m.etiquettes.is_empty() && m.sous_titres.is_empty() && m.coupes.is_empty() && m.chapitres.is_empty() && m.insertions.is_empty() && m.marques.is_empty(),
        None => true,
    }
}

/// VIDÉOS À VENIR RANGÉES D'OFFICE : une prise neuve de Copies d'écran (`copies`) part dans son projet
/// au premier « Préparer le montage ». Une vidéo ouverte d'ailleurs, ou déjà travaillée, ne bouge pas.
pub fn a_ranger_d_office(video: &Path, copies: &Path) -> bool {
    let dossier = video.parent().unwrap_or(Path::new("."));
    videos::cle(dossier) == videos::cle(copies) && prise_neuve(video)
}

/// La marque, sous `Monteur/`, d'un nom gardé : « Renommer le dossier ? » n'est plus demandé.
pub const NOM_GARDE: &str = "nom gardé";

/// Un nom donné d'office, sans titre : « 2026-12-09 14-40 », ou « 2026-12-09 14-40 (2) ».
fn est_nom_sans_titre(nom: &str) -> bool {
    let base = match nom.rsplit_once(" (") {
        Some((b, n)) if n.strip_suffix(')').is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit())) => b,
        _ => nom,
    };
    let c: Vec<char> = base.chars().collect();
    let motif = "0000-00-00 00-00";
    c.len() == motif.len() && c.iter().zip(motif.chars()).all(|(x, m)| if m == '0' { x.is_ascii_digit() } else { *x == m })
}

/// LE NOM DU DOSSIER, UNE FOIS LE TITRE ÉCRIT : le dossier d'un projet rangé encore nommé d'office sans titre
/// (« 2026-12-09 14-40 ») se voit proposer « 2026-12-09 <titre> », une fois. `None` : rien à proposer (pas de
/// titre, un nom choisi, un nom déjà gardé, un projet d'avant).
pub fn nom_propose(dossier: &Path, titre: &str) -> Option<String> {
    let nom = dossier.file_name()?.to_string_lossy().into_owned();
    if !est_nom_sans_titre(&nom) || !crate::rangement::est_range(dossier) || dossier.join(crate::rangement::MONTEUR).join(NOM_GARDE).exists() {
        return None;
    }
    let titre = titre.replace(['\\', ':', '*', '?', '"', '<', '>', '|'], " ");
    let titre = nom_de_projet(&titre)?;
    let propose = format!("{} {titre}", &nom[..10]);
    Some(nom_libre(dossier.parent()?, &propose))
}

/// « Garder ce nom » : le dossier ne se le verra plus proposer.
pub fn garder_le_nom(dossier: &Path) -> Result<(), Erreur> {
    let marque = dossier.join(crate::rangement::MONTEUR).join(NOM_GARDE);
    std::fs::write(&marque, "").map_err(|e| Erreur(format!("{} : {e}", marque.display())))
}

/// Renomme le dossier du projet en `nom`, à côté ; les fiches de ses vidéos suivent. Rend le nouveau dossier. Un nom
/// déjà pris : rien ne bouge.
pub fn renommer(fiches: &mut Fiches, chemin_fiches: &Path, dossier: &Path, nom: &str) -> Result<PathBuf, Erreur> {
    let nom = nom_de_projet(nom).ok_or_else(|| Erreur("Ce nom de projet est vide.".into()))?;
    let ancien = PathBuf::from(videos::cle(dossier));
    let nouveau = ancien.parent().ok_or_else(|| Erreur("Ce dossier n'a pas de parent.".into()))?.join(&nom);
    if nouveau.exists() {
        return Err(Erreur(format!("« {nom} » existe déjà dans {}", nouveau.parent().map(|p| p.display().to_string()).unwrap_or_default())));
    }
    std::fs::rename(&ancien, &nouveau).map_err(|e| Erreur(format!("{} : {e}", ancien.display())))?;
    let suivre = |c: &str| -> Option<String> {
        let reste = Path::new(c).strip_prefix(&ancien).ok()?;
        Some(nouveau.join(reste).to_string_lossy().into_owned())
    };
    let cles: Vec<String> = fiches.fiches.keys().filter(|c| suivre(c).is_some()).cloned().collect();
    for c in cles {
        if let (Some(mut f), Some(n)) = (fiches.fiches.remove(&c), suivre(&c)) {
            if let Some(p) = suivre(&f.projet) {
                f.projet = p;
            }
            fiches.fiches.insert(n, f);
        }
    }
    fiches.ecrire(chemin_fiches, &videos::dossier_defaut(), &videos::rangement_defaut()).map_err(|e| Erreur(format!("fiches : {e}")))?;
    Ok(nouveau)
}

/// RANGER CETTE VIDÉO DANS SON DOSSIER (une prise d'avant, une à la fois) : le nom du projet qu'elle aurait, et ce qui
/// partirait où, pour la confirmation. Rien ne bouge ici.
pub fn plan_d_office(video: &Path, racine: &Path, titre: &str) -> (String, Vec<(PathBuf, PathBuf)>) {
    let nom = nom_libre(racine, &nom_d_office(video, titre));
    let plan = videos::plan_du_deplacement(video, &racine.join(&nom), true);
    (nom, plan)
}

/// La prise part dans un projet à elle, rangé, nommé d'après elle (`nom_d_office`) ; rend le
/// nouveau chemin de la vidéo. Rien n'est écrasé : le nom est pris libre.
pub fn ranger_d_office(fiches: &mut Fiches, chemin_fiches: &Path, video: &Path, racine: &Path, titre: &str) -> Result<PathBuf, Erreur> {
    let nom = nom_libre(racine, &nom_d_office(video, titre));
    ranger_dans_un_projet(fiches, chemin_fiches, video, racine, &nom)
}

/// Copie une vidéo dans le projet ; rend son chemin relatif au dossier du projet (celui que garde
/// le montage). Déjà là à l'identique : elle n'est pas recopiée ; un autre fichier du même nom :
/// on numérote, rien n'est écrasé. La vidéo d'origine n'est pas touchée.
pub fn importer(source: &Path, dossier: &Path) -> Result<String, Erreur> {
    let err = |e: std::io::Error| Erreur(format!("{} : {e}", source.display()));
    let taille = std::fs::metadata(source).map_err(err)?.len();
    let imports = dossier.join(IMPORTS);
    std::fs::create_dir_all(&imports).map_err(err)?;
    let nom = source.file_name().ok_or_else(|| Erreur("Ce n'est pas un fichier.".into()))?.to_string_lossy().into_owned();
    let (base, ext) = match nom.rsplit_once('.') {
        Some((b, e)) => (b.to_string(), format!(".{e}")),
        None => (nom.clone(), String::new()),
    };
    let mut rang = 1;
    let cible = loop {
        let essai = if rang == 1 { imports.join(&nom) } else { imports.join(format!("{base} ({rang}){ext}")) };
        match std::fs::metadata(&essai) {
            Err(_) => break essai,
            Ok(m) if m.len() == taille => {
                return Ok(format!("{IMPORTS}/{}", essai.file_name().unwrap_or_default().to_string_lossy()));
            }
            Ok(_) => rang += 1,
        }
    };
    let partiel = videos::chemin_partiel(&cible);
    std::fs::copy(source, &partiel).map_err(err)?;
    std::fs::rename(&partiel, &cible).map_err(err)?;
    Ok(format!("{IMPORTS}/{}", cible.file_name().unwrap_or_default().to_string_lossy()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jetable(nom: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("monteur-projets-{nom}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn noms_surs() {
        assert_eq!(nom_de_projet("  Graver  une image ").as_deref(), Some("Graver une image"));
        assert_eq!(nom_de_projet("a/b").as_deref(), Some("a b"));
        assert_eq!(nom_de_projet("../secret").as_deref(), Some("secret"));
        assert_eq!(nom_de_projet("   "), None);
        assert_eq!(nom_de_projet(".."), None);
    }

    #[test]
    fn la_prise_part_dans_son_projet_avec_tout_le_reste() {
        let d = jetable("ranger");
        let (copies, projets) = (d.join("Copies"), d.join("Projets"));
        std::fs::create_dir_all(&copies).unwrap();
        let video = copies.join("x.mp4");
        for n in ["x.mp4", "x montage.json", "x vignette YouTube.png", "autre.mp4"] {
            std::fs::write(copies.join(n), n).unwrap();
        }
        let mut fiches = Fiches::default();
        let mut f = crate::fiches::Fiche::default();
        f.titre = "GRAVER".into();
        fiches.fiches.insert(videos::cle(&video), f);
        let chemin_fiches = d.join("fiches.json");
        let nouvelle = ranger_dans_un_projet(&mut fiches, &chemin_fiches, &video, &projets, "Graver une image").unwrap();
        assert!(nouvelle.ends_with("Graver une image/x.mp4") && nouvelle.exists());
        assert!(projets.join("Graver une image/Monteur/x montage.json").exists(), "un projet neuf est rangé");
        assert!(projets.join("Graver une image/YouTube/x vignette YouTube.png").exists());
        assert!(!video.exists(), "déplacée, pas copiée");
        assert!(copies.join("autre.mp4").exists(), "le reste ne bouge pas");
        assert_eq!(fiches.fiches[&videos::cle(&nouvelle)].titre, "GRAVER", "la fiche suit");
        assert_eq!(lister(&projets).len(), 1);
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// Le nom d'office : la date de la prise, puis le titre ; sans titre, la date et l'heure. Un nom
    /// pris ne l'est pas deux fois.
    #[test]
    fn le_nom_d_office() {
        let v = Path::new("/c/2026-12-09 14-40-12.mp4");
        assert_eq!(nom_d_office(v, ""), "2026-12-09 14-40");
        assert_eq!(nom_d_office(v, "  Gnome recto verso "), "2026-12-09 Gnome recto verso");
        assert_eq!(nom_d_office(v, "Gnome : recto/verso ?"), "2026-12-09 Gnome recto verso");
        let d = jetable("libre");
        std::fs::create_dir_all(d.join("2026-12-09 14-40")).unwrap();
        assert_eq!(nom_libre(&d, "2026-12-09 14-40"), "2026-12-09 14-40 (2)");
        assert_eq!(nom_libre(&d, "autre"), "autre");
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// Rangée d'office : seulement une prise neuve de Copies d'écran. Elle part dans un projet rangé
    /// à son nom, et un projet d'avant, qui tient déjà des fichiers, n'est jamais rendu rangé.
    #[test]
    fn la_prise_neuve_rangee_d_office() {
        let d = jetable("office");
        let (copies, ailleurs, projets) = (d.join("Copies"), d.join("Ailleurs"), d.join("Projets"));
        for x in [&copies, &ailleurs] {
            std::fs::create_dir_all(x).unwrap();
        }
        let neuve = copies.join("2026-12-09 14-40-12.mp4");
        std::fs::write(&neuve, "prise").unwrap();
        std::fs::write(copies.join("2026-12-09 14-40-12 webcam.mkv"), "webcam").unwrap();
        // Le montage d'arrivée : la webcam calée, rien d'autre.
        let mut m = crate::montage::Montage { webcam: Some(crate::montage::Webcam::nouvelle("2026-12-09 14-40-12 webcam.mkv".into(), 0.5)), ..Default::default() };
        m.ecrire(&copies.join("2026-12-09 14-40-12 montage.json")).unwrap();
        assert!(a_ranger_d_office(&neuve, &copies));
        std::fs::write(ailleurs.join("v.mp4"), "v").unwrap();
        assert!(!a_ranger_d_office(&ailleurs.join("v.mp4"), &copies), "ouverte d'ailleurs : elle ne bouge pas");
        // Déjà travaillée : une vignette, ou un montage avec des sous-titres.
        let vieille = copies.join("vieille.mp4");
        std::fs::write(&vieille, "v").unwrap();
        std::fs::write(copies.join("vieille vignette YouTube.png"), "png").unwrap();
        assert!(!a_ranger_d_office(&vieille, &copies));
        let dite = copies.join("dite.mp4");
        std::fs::write(&dite, "v").unwrap();
        let mut m = crate::montage::Montage::default();
        m.sous_titres.push(serde_json::from_value(serde_json::json!({"debut": 0.0, "fin": 1.0, "texte": "bonjour"})).unwrap());
        m.ecrire(&copies.join("dite montage.json")).unwrap();
        assert!(!a_ranger_d_office(&dite, &copies));
        // Elle part dans son projet, rangé.
        let mut fiches = Fiches::default();
        let nouvelle = ranger_d_office(&mut fiches, &d.join("fiches.json"), &neuve, &projets, "").unwrap();
        let projet = PathBuf::from(videos::cle(&projets.join("2026-12-09 14-40")));
        assert_eq!(nouvelle, projet.join("2026-12-09 14-40-12.mp4"));
        assert!(projet.join("Monteur/2026-12-09 14-40-12 montage.json").exists());
        assert!(projet.join("2026-12-09 14-40-12 webcam.mkv").exists());
        assert!(!copies.join("2026-12-09 14-40-12 webcam.mkv").exists());
        // Un projet d'avant, qui tient déjà des fichiers : il reste à plat.
        let avant = projets.join("Avant");
        std::fs::create_dir_all(&avant).unwrap();
        std::fs::write(avant.join("a.mp4"), "a").unwrap();
        let mut f2 = Fiches::default();
        ranger_dans_un_projet(&mut f2, &d.join("fiches.json"), &vieille, &projets, "Avant").unwrap();
        assert!(!avant.join("Monteur").exists() && avant.join("vieille vignette YouTube.png").exists(), "un projet d'avant reste à plat");
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// Le titre écrit, le dossier nommé d'office se voit proposer son nom, une fois ; renommé, les fiches suivent.
    #[test]
    fn le_nom_propose_puis_renomme() {
        let d = jetable("renommer");
        let projet = d.join("2026-12-09 14-40");
        std::fs::create_dir_all(projet.join("Monteur")).unwrap();
        assert_eq!(nom_propose(&projet, ""), None, "pas de titre");
        assert_eq!(nom_propose(&projet, "Gnome : recto verso").as_deref(), Some("2026-12-09 Gnome recto verso"));
        let second = d.join("2026-12-09 14-40 (2)");
        std::fs::create_dir_all(second.join("Monteur")).unwrap();
        assert!(nom_propose(&second, "X").is_some(), "le second du même instant aussi");
        let choisi = d.join("Graver une image");
        std::fs::create_dir_all(choisi.join("Monteur")).unwrap();
        assert_eq!(nom_propose(&choisi, "Autre"), None, "un nom choisi");
        let avant = d.join("2026-11-01 10-00");
        std::fs::create_dir_all(&avant).unwrap();
        assert_eq!(nom_propose(&avant, "Autre"), None, "un projet d'avant");
        // Renommé : la vidéo et sa fiche suivent.
        let video = projet.join("2026-12-09 14-40-12.mp4");
        std::fs::write(&video, "prise").unwrap();
        let mut fiches = Fiches::default();
        let f = crate::fiches::Fiche { titre: "GNOME".into(), projet: projet.join("Gnome.monteur").to_string_lossy().into_owned(), ..Default::default() };
        fiches.fiches.insert(videos::cle(&video), f);
        fiches.fiches.insert("/ailleurs/v.mp4".into(), crate::fiches::Fiche::default());
        let nouveau = renommer(&mut fiches, &d.join("fiches.json"), &projet, "2026-12-09 Gnome recto verso").unwrap();
        assert!(!projet.exists() && nouveau.join("2026-12-09 14-40-12.mp4").exists());
        let cle = videos::cle(&nouveau.join("2026-12-09 14-40-12.mp4"));
        assert_eq!(fiches.fiches[&cle].titre, "GNOME", "la fiche suit");
        assert_eq!(fiches.fiches[&cle].projet, nouveau.join("Gnome.monteur").to_string_lossy());
        assert!(fiches.fiches.contains_key("/ailleurs/v.mp4"), "les autres fiches ne bougent pas");
        // Un nom pris : rien ne bouge.
        std::fs::create_dir_all(d.join("Pris")).unwrap();
        assert!(renommer(&mut fiches, &d.join("fiches.json"), &nouveau, "Pris").is_err());
        assert!(nouveau.exists());
        // Gardé : plus proposé.
        let autre = d.join("2026-12-10 09-00");
        std::fs::create_dir_all(autre.join("Monteur")).unwrap();
        garder_le_nom(&autre).unwrap();
        assert_eq!(nom_propose(&autre, "Titre"), None, "un nom gardé");
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// Une prise d'avant : la confirmation dit chaque fichier et sa place, et rien ne bouge avant le oui. Le oui fait
    /// exactement ce qu'elle a dit.
    #[test]
    fn la_prise_d_avant_dit_ce_qui_part_ou() {
        let d = jetable("plan");
        let (copies, projets) = (d.join("Copies"), d.join("Projets"));
        std::fs::create_dir_all(&copies).unwrap();
        for n in ["2026-12-09 14-40-12.mp4", "2026-12-09 14-40-12 vignette YouTube.png", "2026-12-09 14-40-12 avec vignette.mp4", "2026-12-09 14-40-12 montage.json", "2026-12-09 14-40-12.monteur"] {
            std::fs::write(copies.join(n), n).unwrap();
        }
        let video = copies.join("2026-12-09 14-40-12.mp4");
        let (nom, plan) = plan_d_office(&video, &projets, "Gnome recto verso");
        assert_eq!(nom, "2026-12-09 Gnome recto verso");
        let p = projets.join(&nom);
        let cibles: Vec<PathBuf> = plan.iter().map(|(_, c)| c.clone()).collect();
        assert_eq!(cibles.len(), 5);
        assert_eq!(cibles[0], p.join("2026-12-09 14-40-12.mp4"), "la vidéo d'abord");
        for c in ["YouTube/2026-12-09 14-40-12 vignette YouTube.png", "YouTube/2026-12-09 14-40-12 avec vignette.mp4", "Monteur/2026-12-09 14-40-12 montage.json", "2026-12-09 14-40-12.monteur"] {
            assert!(cibles.contains(&p.join(c)), "{c} absent du plan : {cibles:?}");
        }
        assert!(!projets.exists() && video.exists(), "rien ne bouge avant le oui");
        let mut fiches = Fiches::default();
        let nouvelle = ranger_d_office(&mut fiches, &d.join("fiches.json"), &video, &projets, "Gnome recto verso").unwrap();
        let p = PathBuf::from(videos::cle(&p));
        assert_eq!(nouvelle, p.join("2026-12-09 14-40-12.mp4"));
        for (source, cible) in &plan {
            let cible = p.join(cible.strip_prefix(projets.join(&nom)).unwrap());
            assert!(cible.exists() && !source.exists(), "{} : pas fait comme dit", cible.display());
        }
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn importer_sans_jamais_ecraser() {
        let d = jetable("importer");
        let source = d.join("atelier.mp4");
        std::fs::write(&source, "abc").unwrap();
        let projet = d.join("Projet");
        assert_eq!(importer(&source, &projet).unwrap(), "Vidéos importées/atelier.mp4");
        assert!(source.exists(), "l'originale reste");
        // Le même fichier : pas de seconde copie.
        assert_eq!(importer(&source, &projet).unwrap(), "Vidéos importées/atelier.mp4");
        // Un autre du même nom : numéroté.
        std::fs::write(&source, "abcdef").unwrap();
        assert_eq!(importer(&source, &projet).unwrap(), "Vidéos importées/atelier (2).mp4");
        assert_eq!(std::fs::read_to_string(projet.join("Vidéos importées/atelier.mp4")).unwrap(), "abc");
        std::fs::remove_dir_all(&d).unwrap();
    }
}

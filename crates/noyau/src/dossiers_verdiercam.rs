//! LES DOSSIERS DE VERDIERCAM (10/12/2026, Christophe : « Oui, les deux »). Ce soir-là, tout VerdierCAM a été rangé
//! sous `~/VerdierCAM` (`~/Système/rangement-2026-12-10/LISEZMOI.md`) : les trois dossiers du Monteur sont devenus
//! `~/VerdierCAM/Vidéos/Enregistrements/Copies d'écran`, `~/VerdierCAM/Vidéos/Montages` et
//! `~/VerdierCAM/Vidéos/YouTube`, et des liens restent à leur ancienne place, dans `~/Vidéos` et
//! `~/Studio-VerdierCAM`. Sous Linux, ce sont désormais les dossiers d'office (`systeme::videos_verdiercam`).
//!
//! LA REPRISE DES FICHES. `fiches.json` range chaque fiche sous le chemin canonique de sa vidéo
//! (`videos::cle`) : à travers un lien, la vidéo de `~/Vidéos/Copies d'écran` a désormais pour clé son chemin sous
//! `~/VerdierCAM`, et la fiche écrite sous l'ancien chemin ne se retrouvait plus (titre, vignette, envoi). Au
//! lancement, avant de lire les fiches, chaque ancien chemin (clé de fiche, `projet`, `dossier`, `rangement`,
//! `projets`) est récrit vers sa nouvelle place, à condition que le fichier y soit, et que l'ancien chemin, s'il mène
//! encore quelque part, mène au même fichier (le lien). Deux fiches pour la même vidéo : réunies, celle sous le
//! nouveau chemin d'abord. Avant d'écrire, une copie de `fiches.json` est gardée à côté. Rien n'est récrit ailleurs :
//! les projets (`.monteur`) retrouvent leur vidéo à travers le lien, à côté d'eux, ou par la même table
//! (`projet::Projet::retrouver_video`) ; ils prendront le nouveau chemin à leur prochain enregistrement.

use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use crate::Erreur;
use crate::ecriture;

/// Le suffixe de la copie gardée de `fiches.json` avant la reprise.
pub const SUFFIXE_COPIE: &str = "avant-dossiers-verdiercam";

/// Les anciennes places et les nouvelles, de la plus longue à la plus courte. Sous Windows, rien n'a bougé.
pub fn deplacements() -> Vec<(PathBuf, PathBuf)> {
    if cfg!(windows) {
        return Vec::new();
    }
    deplacements_depuis(&crate::systeme::maison(), &crate::systeme::videos())
}

/// `maison` : le dossier de l'utilisateur ; `videos` : son dossier Vidéos (les anciennes places d'office).
pub fn deplacements_depuis(maison: &Path, videos: &Path) -> Vec<(PathBuf, PathBuf)> {
    let nouveau = maison.join("VerdierCAM").join("Vidéos");
    let copies = nouveau.join("Enregistrements").join("Copies d'écran");
    let studio = maison.join("Studio-VerdierCAM");
    vec![
        (videos.join("Copies d'écran"), copies.clone()),
        (videos.join("Projets"), nouveau.join("Montages")),
        (videos.join("YouTube"), nouveau.join("YouTube")),
        (studio.join("Enregistrements"), copies),
        (studio.join("Montages"), nouveau.join("Montages")),
        (studio.join("YouTube"), nouveau.join("YouTube")),
    ]
}

/// Le même fichier ou dossier, liens suivis.
fn meme(a: &Path, b: &Path) -> bool {
    matches!((a.canonicalize(), b.canonicalize()), (Ok(x), Ok(y)) if x == y)
}

/// La nouvelle place de `chemin`, s'il était sous une ancienne place et que le fichier est à la nouvelle ; canonique,
/// comme les clés des fiches. L'ancien chemin qui mène à un autre fichier que le nouveau n'est pas touché.
pub fn nouveau_chemin(chemin: &Path, deplacements: &[(PathBuf, PathBuf)]) -> Option<PathBuf> {
    let (ancien, nouveau) = deplacements.iter().find(|(a, _)| chemin.starts_with(a))?;
    let reste = chemin.strip_prefix(ancien).ok()?;
    let cible = if reste.as_os_str().is_empty() { nouveau.clone() } else { nouveau.join(reste) };
    let cible = cible.canonicalize().ok()?;
    if chemin.exists() && !meme(chemin, &cible) {
        return None;
    }
    (cible.as_path() != chemin).then_some(cible)
}

/// À la réunion de deux fiches, ce que l'ancienne peut compléter dans la neuve : un texte vide, ou rien (`null`, un
/// cadre pas choisi). Un booléen ou un nombre de la fiche neuve est gardé, même faux ou zéro : un `false` choisi
/// depuis ne doit pas redevenir l'ancien `true`.
fn vide(v: &Value) -> bool {
    match v {
        Value::Null => true,
        Value::String(s) => s.is_empty(),
        Value::Bool(_) | Value::Number(_) | Value::Array(_) | Value::Object(_) => false,
    }
}

/// Ce que la reprise a fait.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Bilan {
    /// Les fiches passées sous leur nouveau chemin.
    pub fiches: usize,
    /// Parmi elles, celles réunies à une fiche déjà sous le nouveau chemin.
    pub reunies: usize,
    /// Les autres chemins récrits : `projet` d'une fiche, `dossier`, `rangement`, `projets`.
    pub chemins: usize,
    /// La copie de `fiches.json` d'avant.
    pub copie: PathBuf,
}

/// LA REPRISE DE `fiches.json` (voir l'en-tête). `None` : rien à reprendre, le fichier n'est pas touché. Un fichier
/// illisible n'est pas touché non plus : `Fiches::lire` le mettra de côté comme avant.
pub fn reprendre_les_fiches(chemin: &Path, deplacements: &[(PathBuf, PathBuf)]) -> Result<Option<Bilan>, Erreur> {
    if deplacements.is_empty() {
        return Ok(None);
    }
    let Ok(texte) = std::fs::read_to_string(chemin) else { return Ok(None) };
    let Ok(Value::Object(mut d)) = serde_json::from_str::<Value>(&texte) else { return Ok(None) };
    let mut bilan = Bilan::default();
    let recrire = |v: &mut Value, n: &mut usize| {
        if let Value::String(s) = v
            && !s.is_empty()
            && let Some(p) = nouveau_chemin(Path::new(s.as_str()), deplacements)
        {
            *s = p.to_string_lossy().into_owned();
            *n += 1;
        }
    };
    for nom in ["dossier", "rangement", "projets"] {
        if let Some(v) = d.get_mut(nom) {
            recrire(v, &mut bilan.chemins);
        }
    }
    if let Some(Value::Object(fiches)) = d.get_mut("fiches") {
        let anciennes = std::mem::take(fiches);
        // Les fiches déjà sous un nouveau chemin d'abord : celles qu'on déplace s'y réunissent.
        let (mut garder, mut deplacer) = (Map::new(), Vec::new());
        for (cle, mut fiche) in anciennes {
            if let Some(Value::String(_)) = fiche.get("projet") {
                recrire(fiche.get_mut("projet").expect("vu juste avant"), &mut bilan.chemins);
            }
            match nouveau_chemin(Path::new(&cle), deplacements) {
                Some(p) => deplacer.push((p.to_string_lossy().into_owned(), fiche)),
                None => {
                    garder.insert(cle, fiche);
                }
            }
        }
        for (cle, fiche) in deplacer {
            bilan.fiches += 1;
            match (garder.get_mut(&cle), fiche) {
                (Some(Value::Object(deja)), Value::Object(f)) => {
                    bilan.reunies += 1;
                    for (k, v) in f {
                        if deja.get(&k).is_none_or(vide) {
                            deja.insert(k, v);
                        }
                    }
                }
                (Some(_), _) => {}
                (None, f) => {
                    garder.insert(cle, f);
                }
            }
        }
        *fiches = garder;
    }
    if bilan.fiches == 0 && bilan.chemins == 0 {
        return Ok(None);
    }
    let mut copie = chemin.with_extension(format!("json.{SUFFIXE_COPIE}"));
    if copie.exists() {
        copie = chemin.with_extension(format!("json.{SUFFIXE_COPIE}-{}", std::process::id()));
    }
    std::fs::copy(chemin, &copie).map_err(|e| Erreur(format!("copie des fiches : {e}")))?;
    ecriture::ecrire_json(chemin, "fiches", &d).map_err(|e| Erreur(format!("fiches : {e}")))?;
    bilan.copie = copie;
    Ok(Some(bilan))
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    /// Un faux bureau jetable comme celui du 10/12/2026 : les vidéos sous `VerdierCAM/Vidéos`, des liens à leur ancienne
    /// place dans `Vidéos` et `Studio-VerdierCAM`.
    fn faux_bureau(nom: &str) -> PathBuf {
        let m = std::env::temp_dir().join(format!("monteur-dossiers-{nom}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&m);
        let n = m.join("VerdierCAM/Vidéos");
        for d in ["Enregistrements/Copies d'écran", "Montages/Porte", "YouTube/Gnome"] {
            std::fs::create_dir_all(n.join(d)).unwrap();
        }
        std::fs::write(n.join("Enregistrements/Copies d'écran/2026-12-05 06-11-29.mp4"), "prise").unwrap();
        std::fs::write(n.join("Enregistrements/Copies d'écran/2026-12-06 07-15-30.mp4"), "autre").unwrap();
        std::fs::write(n.join("Montages/Porte/porte.mp4"), "porte").unwrap();
        std::fs::write(n.join("YouTube/Gnome/gnome.mp4"), "gnome").unwrap();
        std::fs::write(n.join("YouTube/Gnome/gnome.monteur"), "{}").unwrap();
        std::fs::create_dir_all(m.join("Vidéos")).unwrap();
        std::fs::create_dir_all(m.join("Studio-VerdierCAM")).unwrap();
        std::os::unix::fs::symlink(n.join("Enregistrements/Copies d'écran"), m.join("Vidéos/Copies d'écran")).unwrap();
        std::os::unix::fs::symlink(n.join("Montages"), m.join("Vidéos/Projets")).unwrap();
        std::os::unix::fs::symlink(n.join("YouTube"), m.join("Studio-VerdierCAM/YouTube")).unwrap();
        m
    }

    /// LES FICHES SUIVENT (10/12/2026) : de fausses fiches sur les anciens chemins, dans un faux bureau jetable. Après
    /// la reprise, chaque fiche est sous le chemin que `videos::cle` donne à sa vidéo, rien n'est perdu, les deux
    /// fiches d'une même vidéo sont réunies, la copie d'avant est gardée ; une vidéo absente de la nouvelle place et
    /// une vidéo ailleurs restent telles quelles. Une deuxième reprise ne fait rien.
    #[test]
    fn les_fiches_suivent_les_dossiers_de_verdiercam() {
        let m = faux_bureau("fiches");
        let (vieux, n) = (m.join("Vidéos"), m.join("VerdierCAM/Vidéos"));
        let deplacements = deplacements_depuis(&m, &vieux);
        let ancien = |p: &str| vieux.join(p).to_string_lossy().into_owned();
        let prise = n.join("Enregistrements/Copies d'écran/2026-12-05 06-11-29.mp4");
        let autre = n.join("Enregistrements/Copies d'écran/2026-12-06 07-15-30.mp4");
        let cle = |p: &Path| crate::videos::cle(p);
        let fiches = serde_json::json!({
            "version": 1,
            "dossier": ancien("Copies d'écran"),
            "rangement": ancien("YouTube"),
            "projets": m.join("Studio-VerdierCAM/YouTube/Gnome").to_string_lossy(),
            "fiches": {
                ancien("Copies d'écran/2026-12-05 06-11-29.mp4"): {"titre": "Usiner une porte", "youtube_id": "abc", "projet": m.join("Studio-VerdierCAM/YouTube/Gnome/gnome.monteur").to_string_lossy()},
                ancien("Copies d'écran/2026-12-06 07-15-30.mp4"): {"titre": "", "ligne1": "ancienne ligne", "temps": 4.5, "ignoree": true, "vignette_ns": 12, "cadre": [0, 0, 640, 360], "sous_titre": "ancien"},
                cle(&autre): {"titre": "Titre neuf", "ligne1": "", "temps": 0, "ignoree": false, "cadre": null},
                ancien("Projets/Porte/porte.mp4"): {"titre": "Porte"},
                ancien("Copies d'écran/disparue.mp4"): {"titre": "Partie"},
                "/ailleurs/x.mp4": {"titre": "Ailleurs"}
            },
            "autre_reglage": 3
        });
        let chemin = m.join("fiches.json");
        std::fs::write(&chemin, serde_json::to_string_pretty(&fiches).unwrap()).unwrap();
        let bilan = reprendre_les_fiches(&chemin, &deplacements).unwrap();
        let apres: Value = serde_json::from_str(&std::fs::read_to_string(&chemin).unwrap()).unwrap();
        let copie: Value = std::fs::read_to_string(chemin.with_extension(format!("json.{SUFFIXE_COPIE}"))).map(|t| serde_json::from_str(&t).unwrap()).unwrap_or_default();
        let encore = reprendre_les_fiches(&chemin, &deplacements).unwrap();
        // La table du Monteur : `Fiches::lire` relit le fichier repris, et la fiche se trouve par la clé de sa vidéo.
        let relues = crate::fiches::Fiches::lire(&chemin).unwrap();
        let projet = cle(&n.join("YouTube/Gnome/gnome.monteur"));
        let _ = std::fs::remove_dir_all(&m);

        let f = &apres["fiches"];
        assert_eq!(f[cle(&prise)]["titre"], "Usiner une porte", "la fiche suit sa vidéo : {f:#}");
        assert_eq!(f[cle(&prise)]["youtube_id"], "abc");
        assert_eq!(f[cle(&prise)]["projet"], projet.as_str(), "le projet de la fiche suit, par le lien de Studio-VerdierCAM");
        assert_eq!(f[cle(&autre)]["titre"], "Titre neuf", "réunies : la fiche sous le nouveau chemin d'abord");
        assert_eq!(f[cle(&autre)]["ligne1"], "ancienne ligne", "réunies : rien de perdu");
        assert_eq!(f[cle(&autre)]["sous_titre"], "ancien", "réunies : une clé absente de la neuve, complétée");
        assert_eq!(f[cle(&autre)]["cadre"], serde_json::json!([0, 0, 640, 360]), "réunies : un cadre pas choisi dans la neuve, complété");
        assert_eq!(f[cle(&autre)]["temps"], 0, "réunies : un nombre de la neuve est gardé, même zéro");
        assert_eq!(f[cle(&autre)]["ignoree"], false, "réunies : un booléen de la neuve est gardé, même faux");
        assert_eq!(f[cle(&autre)]["vignette_ns"], 12, "réunies : un nombre absent de la neuve, complété");
        assert_eq!(f[cle(&n.join("Montages/Porte/porte.mp4"))]["titre"], "Porte");
        assert_eq!(f[ancien("Copies d'écran/disparue.mp4")]["titre"], "Partie", "pas de fichier à la nouvelle place : gardée telle quelle");
        assert_eq!(f["/ailleurs/x.mp4"]["titre"], "Ailleurs");
        assert_eq!(f.as_object().map(Map::len), Some(5));
        assert_eq!(apres["dossier"], cle(&n.join("Enregistrements/Copies d'écran")));
        assert_eq!(apres["rangement"], cle(&n.join("YouTube")), "plus rien à l'ancienne place, le dossier à la nouvelle : récrit");
        assert_eq!(apres["projets"], cle(&n.join("YouTube/Gnome")), "par le lien de Studio-VerdierCAM");
        assert_eq!(apres["autre_reglage"], 3);
        assert_eq!(copie, fiches, "la copie d'avant, telle quelle");
        assert_eq!(bilan.map(|b| (b.fiches, b.reunies, b.chemins)), Some((3, 1, 4)));
        assert_eq!(encore, None, "une deuxième reprise ne fait rien");
        assert_eq!(relues.fiches.get(&cle(&prise)).map(|f| f.titre.as_str()), Some("Usiner une porte"));
    }

    /// À la main, sur une COPIE des vraies fiches (jamais les vraies) : `MONTEUR2_ESSAI_FICHES=<copie> cargo test -p
    /// noyau essai_reprise -- --ignored --nocapture`. Récrit la copie et garde sa copie d'avant à côté.
    #[test]
    #[ignore]
    fn essai_reprise_sur_une_copie() {
        let copie = PathBuf::from(std::env::var_os("MONTEUR2_ESSAI_FICHES").expect("MONTEUR2_ESSAI_FICHES"));
        assert!(!copie.starts_with(crate::systeme::donnees()), "une copie, pas les vraies fiches");
        let bilan = reprendre_les_fiches(&copie, &deplacements()).unwrap();
        eprintln!("{bilan:?}");
    }

    /// Un ancien chemin qui mène à un autre fichier que le nouveau n'est pas récrit ; un chemin hors des anciennes
    /// places non plus.
    #[test]
    fn un_autre_fichier_n_est_pas_pris_pour_le_meme() {
        let m = faux_bureau("autre");
        let vieux = m.join("Vidéos");
        let deplacements = deplacements_depuis(&m, &vieux);
        std::fs::create_dir_all(vieux.join("YouTube/Gnome")).unwrap();
        std::fs::write(vieux.join("YouTube/Gnome/gnome.mp4"), "un autre").unwrap();
        let distinct = nouveau_chemin(&vieux.join("YouTube/Gnome/gnome.mp4"), &deplacements);
        let par_le_lien = nouveau_chemin(&vieux.join("Projets/Porte/porte.mp4"), &deplacements);
        let ailleurs = nouveau_chemin(&m.join("Images/x.png"), &deplacements);
        let attendu = m.join("VerdierCAM/Vidéos/Montages/Porte/porte.mp4").canonicalize().ok();
        let _ = std::fs::remove_dir_all(&m);
        assert_eq!(distinct, None, "deux fichiers différents");
        assert_eq!(par_le_lien, attendu, "à travers le lien, le même fichier");
        assert_eq!(ailleurs, None);
    }
}

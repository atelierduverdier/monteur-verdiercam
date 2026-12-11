//! UNE VIDÉO, UN DOSSIER (10/12/2026, `docs/chantiers/une-video-un-dossier.md` ; Christophe, 09/12/2026 : « j'en mets
//! partout et j'y comprends rien »). Où va chaque fichier qu'une prise fait naître.
//!
//! Un projet RANGÉ a un sous-dossier `Monteur/` : c'est sa marque, posée à sa création. La prise, sa webcam et son
//! `.monteur` y restent en tête ; ce qui part sur YouTube va dans `YouTube/`, les réels dans `Réels/`, les brouillons
//! dans `Brouillons/`, et ce que le Monteur garde pour lui (le montage, les journaux, les relevés) dans `Monteur/`.
//!
//! Partout ailleurs (Copies d'écran, un projet d'avant), tout reste à côté de la prise, comme avant. Et la lecture
//! cherche toujours aussi à l'ancienne place : un projet d'avant s'ouvre tel quel.

use std::path::{Path, PathBuf};

/// Le sous-dossier qui marque un projet rangé.
pub const MONTEUR: &str = "Monteur";
pub const YOUTUBE: &str = "YouTube";
pub const REELS: &str = "Réels";
pub const BROUILLONS: &str = "Brouillons";
/// Les écrans bruts d'une prise à deux écrans : un sous-dossier partout, rangé ou non (`capture.rs`).
pub const ECRANS: &str = "écrans";
/// La copie du journal des gestes de VerdierCAM, sous `Monteur/` : après les journaux traduits.
pub const GESTES: &str = "gestes";

/// La place d'un fichier dans le dossier de sa prise.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// En tête, à côté de la prise.
    Racine,
    YouTube,
    Reels,
    Brouillons,
    Monteur,
    /// La copie du journal des gestes (`Monteur/gestes/`).
    Gestes,
    /// Les écrans bruts (`écrans/`, rangé ou non).
    Ecrans,
}

impl Place {
    /// Le sous-dossier de cette place, dans un projet rangé (`range`) ou non.
    pub fn sous_dossier(self, range: bool) -> Option<PathBuf> {
        match self {
            Place::Ecrans => Some(ECRANS.into()),
            Place::Racine => None,
            _ if !range => None,
            Place::YouTube => Some(YOUTUBE.into()),
            Place::Reels => Some(REELS.into()),
            Place::Brouillons => Some(BROUILLONS.into()),
            Place::Monteur => Some(MONTEUR.into()),
            Place::Gestes => Some(Path::new(MONTEUR).join(GESTES)),
        }
    }
}

/// Les fichiers nommés « <prise><suffixe> » et leur place.
const PLACES: [(&str, Place); 18] = [
    (crate::SUFFIXE_PNG, Place::YouTube),
    (crate::SUFFIXE_JPG, Place::YouTube),
    (crate::SUFFIXE_MONTEE, Place::YouTube),
    (crate::SUFFIXE_DESCRIPTION, Place::YouTube),
    (crate::SUFFIXE_MONTAGE, Place::YouTube),
    (crate::SUFFIXE_MONTAGE_1440, Place::YouTube),
    (crate::SUFFIXE_SRT_MONTAGE_1440, Place::YouTube),
    (crate::SUFFIXE_SRT_MONTAGE, Place::YouTube),
    (crate::SUFFIXE_SRT, Place::YouTube),
    (crate::SUFFIXE_COURT, Place::Reels),
    (crate::SUFFIXE_GIF, Place::Reels),
    (crate::SUFFIXE_BROUILLON, Place::Brouillons),
    (crate::SUFFIXE_PROJET, Place::Monteur),
    (crate::SUFFIXE_CARTON, Place::Monteur),
    (crate::SUFFIXE_MUSIQUE_CARTON, Place::Monteur),
    (crate::SUFFIXE_WEBCAM, Place::Racine),
    (crate::EXTENSION_PROJET, Place::Racine),
    (SUFFIXE_COPIE_GESTES, Place::Gestes),
];

/// La copie du journal des gestes : « gestes <prise> VerdierCAM.jsonl ». Son nom la lie à sa prise, et elle part avec.
pub const SUFFIXE_COPIE_GESTES: &str = " VerdierCAM.jsonl";

/// Un projet rangé : il a son `Monteur/`.
pub fn est_range(dossier: &Path) -> bool {
    dossier.join(MONTEUR).is_dir()
}

/// Le dossier de la prise : celui de la vidéo, ou celui du projet pour une vidéo montée rangée dans un sous-dossier.
pub fn dossier_de(video: &Path) -> PathBuf {
    let parent = video.parent().unwrap_or(Path::new("."));
    if let (Some(nom), Some(haut)) = (parent.file_name(), parent.parent())
        && [YOUTUBE, REELS, BROUILLONS].iter().any(|s| nom == *s)
        && est_range(haut)
    {
        return haut.to_path_buf();
    }
    parent.to_path_buf()
}

fn stem(p: &Path) -> String {
    p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}

/// La place du fichier `nom` de la prise `video`, d'après son nom.
pub fn place_du_fichier(video: &Path, nom: &str) -> Place {
    let prise = stem(video);
    let source = crate::videos::nom_source(video);
    if [format!("gestes {prise} deux écrans.jsonl"), format!("gestes {prise} écran entier.jsonl"), format!("place {prise}.jsonl")]
        .iter()
        .any(|n| n == nom)
    {
        return Place::Monteur;
    }
    if nom.strip_prefix("gestes ").and_then(|r| r.strip_prefix(source.as_str())) == Some(SUFFIXE_COPIE_GESTES) {
        return Place::Gestes;
    }
    let Some(reste) = nom.strip_prefix(source.as_str()) else { return Place::Racine };
    if let Some((_, place)) = PLACES.iter().find(|(s, _)| *s == reste) {
        return *place;
    }
    // Un réel : « <prise> réel 2.mp4 ».
    if reste.strip_prefix(" réel ").and_then(|r| r.strip_suffix(".mp4")).is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit())) {
        return Place::Reels;
    }
    Place::Racine
}

/// Le chemin d'un fichier de place `place` dans `dossier`, rangé ou non.
fn a_sa_place(dossier: &Path, place: Place, nom: &str) -> PathBuf {
    match place.sous_dossier(est_range(dossier)) {
        Some(s) => dossier.join(s).join(nom),
        None => dossier.join(nom),
    }
}

/// OÙ ÉCRIRE le fichier `nom` de la prise `video` : à sa place dans un projet rangé, à côté de la prise ailleurs.
/// Le sous-dossier n'est pas créé ici : `ecrire_atomique` et le rendu le créent.
pub fn chemin_dans_le_projet(video: &Path, nom: &str) -> PathBuf {
    a_sa_place(&dossier_de(video), place_du_fichier(video, nom), nom)
}

/// Où écrire le fichier qu'on a lu en `lu` (un des journaux de `ecrans`) : le même nom, à sa place.
pub fn pour_ecrire(video: &Path, lu: &Path) -> PathBuf {
    chemin_dans_le_projet(video, &lu.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())
}

/// OÙ LIRE le fichier `nom` de la prise `video` : à sa place ; sinon à l'ancienne, à côté de la prise (un projet
/// d'avant, un fichier posé à la main) ; ni l'un ni l'autre : à sa place.
pub fn chemin_lu(video: &Path, nom: &str) -> PathBuf {
    let neuf = chemin_dans_le_projet(video, nom);
    if neuf.exists() {
        return neuf;
    }
    let ancien = dossier_de(video).join(nom);
    if ancien.exists() { ancien } else { neuf }
}

/// Où chercher le journal des gestes d'une prise, dans l'ordre : les journaux traduits (sous `Monteur/` d'un projet
/// rangé, à côté de la prise ailleurs), la copie du journal brut, puis `gestes` (`~/.local/share/monteur/gestes`).
pub fn dossiers_du_journal(video: &Path, gestes: &Path) -> Vec<PathBuf> {
    let d = dossier_de(video);
    let mut v = Vec::new();
    if est_range(&d) {
        v.push(d.join(MONTEUR));
    }
    v.push(d.clone());
    if est_range(&d) {
        v.push(d.join(MONTEUR).join(GESTES));
    }
    v.push(gestes.to_path_buf());
    v
}

/// Le dossier d'un projet qu'on vient de vider : effacé avec ses sous-dossiers s'il ne tient plus AUCUN fichier
/// (`remove_dir` refuse un dossier qui n'est pas vide : un fichier n'est jamais effacé). Rend vrai s'il a disparu.
pub fn retirer_si_vide(dossier: &Path) -> bool {
    fn sans_fichier(d: &Path) -> bool {
        let Ok(entrees) = std::fs::read_dir(d) else { return false };
        entrees.filter_map(Result::ok).all(|e| e.file_type().is_ok_and(|t| t.is_dir()) && sans_fichier(&e.path()))
    }
    fn retirer(d: &Path) {
        if let Ok(entrees) = std::fs::read_dir(d) {
            for e in entrees.filter_map(Result::ok) {
                retirer(&e.path());
            }
        }
        let _ = std::fs::remove_dir(d);
    }
    if !sans_fichier(dossier) {
        return false;
    }
    retirer(dossier);
    !dossier.exists()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jetable(nom: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("monteur-rangement-{nom}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// Chaque fichier a sa place, d'après son nom.
    #[test]
    fn chaque_fichier_a_sa_place() {
        let v = Path::new("/p/2026-12-09 14-40-12.mp4");
        let place = |n: &str| place_du_fichier(v, n);
        assert_eq!(place("2026-12-09 14-40-12 vignette YouTube.png"), Place::YouTube);
        assert_eq!(place("2026-12-09 14-40-12 description YouTube.txt"), Place::YouTube);
        assert_eq!(place("2026-12-09 14-40-12 montage YouTube.fr.srt"), Place::YouTube);
        assert_eq!(place("2026-12-09 14-40-12 avec vignette.mp4"), Place::YouTube);
        assert_eq!(place("2026-12-09 14-40-12 montage YouTube 1440p.mp4"), Place::YouTube);
        assert_eq!(place("2026-12-09 14-40-12 montage YouTube 1440p.fr.srt"), Place::YouTube);
        assert_eq!(place("2026-12-09 14-40-12 réel 3.mp4"), Place::Reels);
        assert_eq!(place("2026-12-09 14-40-12 court.mp4"), Place::Reels);
        assert_eq!(place("2026-12-09 14-40-12 extrait.gif"), Place::Reels);
        assert_eq!(place("2026-12-09 14-40-12 brouillon.mp4"), Place::Brouillons);
        assert_eq!(place("2026-12-09 14-40-12 montage.json"), Place::Monteur);
        assert_eq!(place("gestes 2026-12-09 14-40-12 deux écrans.jsonl"), Place::Monteur);
        assert_eq!(place("gestes 2026-12-09 14-40-12 écran entier.jsonl"), Place::Monteur);
        assert_eq!(place("place 2026-12-09 14-40-12.jsonl"), Place::Monteur);
        assert_eq!(place("gestes 2026-12-09 14-40-12 VerdierCAM.jsonl"), Place::Gestes);
        assert_eq!(place("2026-12-09 14-40-12 webcam.mkv"), Place::Racine);
        assert_eq!(place("2026-12-09 14-40-12.monteur"), Place::Racine);
        assert_eq!(place("2026-12-09 14-40-12.mp4"), Place::Racine);
        assert_eq!(place("une autre.mp4"), Place::Racine);
        assert_eq!(place("2026-12-09 14-40-12 réel .mp4"), Place::Racine, "un réel a un numéro");
    }

    /// Dans un projet rangé, chaque fichier s'écrit à sa place ; ailleurs, à côté de la prise, comme avant.
    #[test]
    fn range_a_sa_place_ailleurs_a_cote() {
        let d = jetable("ecrire");
        let (copies, projet) = (d.join("Copies"), d.join("Projet"));
        std::fs::create_dir_all(&copies).unwrap();
        std::fs::create_dir_all(projet.join(MONTEUR)).unwrap();
        let ici = copies.join("x.mp4");
        assert_eq!(chemin_dans_le_projet(&ici, "x vignette YouTube.png"), copies.join("x vignette YouTube.png"));
        assert_eq!(chemin_dans_le_projet(&ici, "x montage.json"), copies.join("x montage.json"));
        let p = projet.join("x.mp4");
        assert_eq!(chemin_dans_le_projet(&p, "x vignette YouTube.png"), projet.join("YouTube/x vignette YouTube.png"));
        assert_eq!(chemin_dans_le_projet(&p, "x montage.json"), projet.join("Monteur/x montage.json"));
        assert_eq!(chemin_dans_le_projet(&p, "x réel 1.mp4"), projet.join("Réels/x réel 1.mp4"));
        assert_eq!(chemin_dans_le_projet(&p, "x brouillon.mp4"), projet.join("Brouillons/x brouillon.mp4"));
        assert_eq!(chemin_dans_le_projet(&p, "gestes x VerdierCAM.jsonl"), projet.join("Monteur/gestes/gestes x VerdierCAM.jsonl"));
        assert_eq!(chemin_dans_le_projet(&p, "x webcam.mkv"), projet.join("x webcam.mkv"));
        assert_eq!(chemin_dans_le_projet(&p, "x.monteur"), projet.join("x.monteur"));
        // La vidéo montée, rangée dans YouTube/ : ses fichiers sont ceux de sa prise.
        let montee = projet.join("YouTube/x avec vignette.mp4");
        assert_eq!(chemin_dans_le_projet(&montee, "x montage.json"), projet.join("Monteur/x montage.json"));
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// La lecture prend la place neuve, sinon l'ancienne (à côté de la prise), sinon la neuve.
    #[test]
    fn l_ancienne_place_relue() {
        let d = jetable("lire");
        std::fs::create_dir_all(d.join(MONTEUR)).unwrap();
        let p = d.join("x.mp4");
        let neuf = d.join("YouTube/x description YouTube.txt");
        assert_eq!(chemin_lu(&p, "x description YouTube.txt"), neuf, "ni l'un ni l'autre : la place neuve");
        std::fs::write(d.join("x description YouTube.txt"), "ancien").unwrap();
        assert_eq!(chemin_lu(&p, "x description YouTube.txt"), d.join("x description YouTube.txt"), "l'ancienne place");
        std::fs::create_dir_all(neuf.parent().unwrap()).unwrap();
        std::fs::write(&neuf, "neuf").unwrap();
        assert_eq!(chemin_lu(&p, "x description YouTube.txt"), neuf, "la neuve d'abord");
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// Le journal : les traduits d'abord, puis la copie, puis le dossier des gestes.
    #[test]
    fn ou_chercher_le_journal() {
        let d = jetable("journal");
        let g = Path::new("/donnees/gestes");
        assert_eq!(dossiers_du_journal(&d.join("x.mp4"), g), vec![d.clone(), g.to_path_buf()]);
        std::fs::create_dir_all(d.join(MONTEUR)).unwrap();
        assert_eq!(dossiers_du_journal(&d.join("x.mp4"), g), vec![d.join("Monteur"), d.clone(), d.join("Monteur/gestes"), g.to_path_buf()]);
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// Un dossier vidé disparaît avec ses sous-dossiers vides ; un seul fichier dedans, et rien ne bouge.
    #[test]
    fn un_dossier_vide_se_retire_jamais_un_fichier() {
        let d = jetable("retirer");
        let projet = d.join("P");
        std::fs::create_dir_all(projet.join("Monteur/gestes")).unwrap();
        std::fs::create_dir_all(projet.join("YouTube")).unwrap();
        std::fs::write(projet.join("YouTube/reste.txt"), "garde-moi").unwrap();
        assert!(!retirer_si_vide(&projet), "un fichier dedans : rien ne bouge");
        assert!(projet.join("Monteur/gestes").is_dir() && projet.join("YouTube/reste.txt").exists());
        std::fs::remove_file(projet.join("YouTube/reste.txt")).unwrap();
        assert!(retirer_si_vide(&projet));
        assert!(!projet.exists());
        std::fs::remove_dir_all(&d).unwrap();
    }
}

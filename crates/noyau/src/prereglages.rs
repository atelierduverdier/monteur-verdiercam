//! Les préréglages de rendu. Le premier est le rendu de toujours.

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Prereglage {
    pub nom: &'static str,
    pub detail: &'static str,
    /// Le fichier de sortie, à côté de la prise.
    pub suffixe: &'static str,
    /// Filtre d'image ffmpeg, sur l'image peinte.
    pub image: Option<&'static str>,
    /// Réglages x264 ; `None` : pas de H.264 (GIF).
    pub x264: Option<(&'static str, &'static str)>,
    pub son: bool,
    /// Vignette en tête et sous-titres à part : la vraie sortie pour YouTube.
    pub youtube: bool,
    pub duree_max: Option<f64>,
}

/// Les sous-titres à part d'un rendu YouTube : son nom, en `.fr.srt` (« <prise> montage YouTube 1440p.fr.srt »).
pub fn srt_a_part(pre: &Prereglage) -> String {
    format!("{}.fr.srt", pre.suffixe.strip_suffix(".mp4").unwrap_or(pre.suffixe))
}

pub const PREREGLAGES: [Prereglage; 5] = [
    Prereglage {
        nom: "YouTube",
        detail: "taille de la prise · H.264 · AAC 192k",
        suffixe: crate::SUFFIXE_MONTAGE,
        image: None,
        x264: Some(("18", "medium")),
        son: true,
        youtube: true,
        duree_max: None,
    },
    Prereglage {
        nom: "YouTube 1440p",
        detail: "agrandie : mieux compressée par YouTube",
        suffixe: crate::SUFFIXE_MONTAGE_1440,
        image: Some("scale=-2:1440:flags=lanczos"),
        x264: Some(("18", "medium")),
        son: true,
        youtube: true,
        duree_max: None,
    },
    Prereglage {
        nom: "Court vertical 9:16",
        detail: "1080 × 1920 · centre · 60 s au plus",
        suffixe: crate::SUFFIXE_COURT,
        image: Some("crop=ih*9/16:ih,scale=1080:1920:flags=lanczos"),
        x264: Some(("20", "medium")),
        son: true,
        youtube: false,
        duree_max: Some(60.0),
    },
    Prereglage {
        nom: "Brouillon rapide",
        detail: "720p · pour se relire",
        suffixe: crate::SUFFIXE_BROUILLON,
        image: Some("scale=-2:720:flags=bilinear"),
        x264: Some(("28", "veryfast")),
        son: true,
        youtube: false,
        duree_max: None,
    },
    Prereglage {
        nom: "Extrait GIF",
        detail: "800 px · 15 i/s · sans son · 15 s au plus",
        suffixe: crate::SUFFIXE_GIF,
        image: Some("fps=15,scale=800:-2:flags=lanczos,split[a][b];[a]palettegen=stats_mode=diff[p];[b][p]paletteuse"),
        x264: None,
        son: false,
        youtube: false,
        duree_max: Some(15.0),
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    /// Chaque préréglage écrit son propre fichier : aucun n'écrase celui d'un autre (YouTube 1440p écrasait YouTube).
    /// Chacun a sa place dans un projet rangé, et ses sous-titres à part portent son nom.
    #[test]
    fn chaque_rendu_son_fichier() {
        for (i, a) in PREREGLAGES.iter().enumerate() {
            for b in &PREREGLAGES[i + 1..] {
                assert_ne!(a.suffixe, b.suffixe, "{} et {} écrivent le même fichier", a.nom, b.nom);
            }
            let video = std::path::Path::new("/p/x.mp4");
            let place = crate::rangement::place_du_fichier(video, &format!("x{}", a.suffixe));
            assert_ne!(place, crate::rangement::Place::Racine, "{} sans place", a.nom);
        }
        assert_eq!(srt_a_part(&PREREGLAGES[0]), crate::SUFFIXE_SRT_MONTAGE);
        assert_eq!(srt_a_part(&PREREGLAGES[1]), crate::SUFFIXE_SRT_MONTAGE_1440);
    }
}

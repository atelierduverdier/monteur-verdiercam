//! UN RENDU PLUS RAPIDE (08/12/2026, `docs/quinze-idees.md`, idée 8). L'encodeur de la carte graphique, quand ffmpeg en
//! trouve un qui marche : chacun est essayé une fois, sur une seconde noire, au premier rendu, et le résultat est retenu
//! (`chemin_retenu`). Sinon x264, comme avant. Le Brouillon le prend avec un petit débit ; YouTube et les autres avec un
//! débit assez haut pour ne pas perdre en qualité.
//!
//! Mesuré le 08/12/2026 sur la Radeon RX 7600 de l'atelier (VAAPI), 10 s en 1920 × 1200 : 1,3 s contre 2,7 s pour x264
//! (preset medium, crf 18), SSIM 0,998 entre les deux.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

/// Un encodeur H.264.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Encodeur {
    #[default]
    X264,
    Vaapi,
    Nvenc,
    Amf,
    Qsv,
}

/// Le périphérique VAAPI : `MONTEUR2_VAAPI` le remplace (les contrôles y mettent un chemin qui n'existe pas).
fn peripherique_vaapi() -> String {
    std::env::var("MONTEUR2_VAAPI").unwrap_or_else(|_| "/dev/dri/renderD128".into())
}

impl Encodeur {
    /// Son nom pour ffmpeg, et dans le fichier retenu.
    pub fn nom(self) -> &'static str {
        match self {
            Self::X264 => "libx264",
            Self::Vaapi => "h264_vaapi",
            Self::Nvenc => "h264_nvenc",
            Self::Amf => "h264_amf",
            Self::Qsv => "h264_qsv",
        }
    }

    pub fn depuis_nom(nom: &str) -> Option<Self> {
        [Self::X264, Self::Vaapi, Self::Nvenc, Self::Amf, Self::Qsv].into_iter().find(|e| e.nom() == nom.trim())
    }

    pub fn materiel(self) -> bool {
        self != Self::X264
    }

    /// Les encodeurs de la carte refusent les petites images (VAAPI : moins de 128 px, vu le 08/12/2026) : x264 alors,
    /// sans passer par un échec qui ferait retenir x264 pour de bon.
    pub fn pour_la_taille(self, l: u32, h: u32) -> Self {
        if self.materiel() && (l < 128 || h < 128) { Self::X264 } else { self }
    }

    /// Ceux de la carte graphique à essayer, dans l'ordre, sur ce système.
    pub fn candidats() -> &'static [Encodeur] {
        if cfg!(windows) { &[Self::Nvenc, Self::Amf, Self::Qsv] } else { &[Self::Vaapi, Self::Nvenc, Self::Qsv] }
    }

    /// Ce qui va avant les entrées d'ffmpeg (le périphérique de VAAPI).
    pub fn avant_entrees(self) -> Vec<String> {
        match self {
            Self::Vaapi => vec!["-vaapi_device".into(), peripherique_vaapi()],
            _ => Vec::new(),
        }
    }

    /// Ce qui s'ajoute au bout du filtre d'image (VAAPI veut ses images dans la carte).
    pub fn filtre(self) -> Option<&'static str> {
        (self == Self::Vaapi).then_some("format=nv12,hwupload")
    }

    /// Les réglages de l'encodage : x264 avec son crf et sa vitesse, comme avant ; un encodeur de la carte avec un débit
    /// visé (`debit`, en bits par seconde), deux fois plus au plus fort.
    pub fn arguments(self, crf: &str, vitesse: &str, debit: u64) -> Vec<String> {
        let mut a: Vec<String> = match self {
            Self::X264 => ["-c:v", "libx264", "-crf", crf, "-preset", vitesse, "-pix_fmt", "yuv420p"].map(String::from).to_vec(),
            e => {
                let mut a = vec!["-c:v".to_string(), e.nom().into(), "-b:v".into(), debit.to_string(), "-maxrate".into(), (2 * debit).to_string(), "-bufsize".into(), (2 * debit).to_string()];
                if e != Self::Vaapi {
                    a.extend(["-pix_fmt".into(), "yuv420p".into()]);
                }
                a
            }
        };
        a.extend(["-movflags".into(), "+faststart".into()]);
        a
    }

    /// L'essai : une seconde noire encodée pour rien.
    pub fn commande_essai(self) -> Vec<String> {
        let mut c: Vec<String> = ["ffmpeg", "-v", "error", "-y", "-nostats"].map(String::from).to_vec();
        c.extend(self.avant_entrees());
        c.extend(["-f", "lavfi", "-i", "color=c=black:s=256x256:r=30:d=1"].map(String::from));
        if let Some(f) = self.filtre() {
            c.extend(["-vf".into(), f.into()]);
        }
        c.extend(self.arguments("23", "veryfast", 2_000_000).into_iter().filter(|a| a != "-movflags" && a != "+faststart"));
        c.extend(["-f", "null", "-"].map(String::from));
        c
    }
}

/// La hauteur que donne le filtre d'image d'un préréglage (`scale=-2:720`), s'il la fixe.
fn hauteur_du_filtre(image: Option<&str>) -> Option<u32> {
    let reste = image?.split("scale=").nth(1)?;
    let (l, h) = reste.split_once(':')?;
    let h: String = h.chars().take_while(char::is_ascii_digit).collect();
    (l == "-2").then(|| h.parse().ok()).flatten()
}

/// Le débit visé pour un encodeur de la carte : 0,25 bit par pixel et par image pour YouTube (17 Mb/s en 1920 × 1200 à
/// 30 i/s), 0,08 pour le Brouillon ; la taille est celle de la sortie (après le filtre du préréglage).
pub fn debit(l: u32, h: u32, ips: f64, image: Option<&str>, brouillon: bool) -> u64 {
    let (l, h) = match hauteur_du_filtre(image) {
        Some(ho) if h > 0 => (l as f64 * ho as f64 / h as f64, ho as f64),
        _ => (l as f64, h as f64),
    };
    let par_pixel = if brouillon { 0.08 } else { 0.25 };
    (l * h * ips.max(1.0) * par_pixel) as u64
}

/// L'encodeur à prendre : celui retenu s'il se lit, sinon le premier des candidats que `essayer` accepte, sinon x264.
/// Le second : faut-il le retenir (il vient d'être essayé) ?
pub fn choisir(retenu: Option<&str>, mut essayer: impl FnMut(Encodeur) -> bool) -> (Encodeur, bool) {
    if let Some(e) = retenu.and_then(Encodeur::depuis_nom) {
        return (e, false);
    }
    (Encodeur::candidats().iter().copied().find(|&e| essayer(e)).unwrap_or(Encodeur::X264), true)
}

/// Où le choix est retenu.
pub fn chemin_retenu() -> PathBuf {
    crate::systeme::donnees().join("encodeur")
}

/// L'essai pour de vrai : ffmpeg sort sans erreur.
pub fn essayer(e: Encodeur) -> bool {
    let c = e.commande_essai();
    crate::systeme::commande(&c[0])
        .args(&c[1..])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// L'encodeur de ce poste : retenu, ou essayé puis retenu.
pub fn encodeur_du_poste() -> Encodeur {
    let chemin = chemin_retenu();
    let retenu = std::fs::read_to_string(&chemin).ok();
    let (e, nouveau) = choisir(retenu.as_deref(), essayer);
    if nouveau {
        let _ = std::fs::write(&chemin, e.nom());
    }
    e
}

/// H264_VAAPI ÉCHOUE SYSTÉMATIQUEMENT SUR LE CHEMIN D'UN RÉEL (11/12/2026, son recadrage vertical : voir
/// `rendu::rendre`). Mémorisé pour cette SÉANCE SEULEMENT (pas sur le disque, à la différence de
/// `chemin_retenu`) : un rendu sans filtre d'image continue d'essayer la carte, qui marche pour lui ; un
/// réel ne la retentera plus après son premier échec, pour ne pas payer le coût de l'essai à chaque réel.
/// Remis à faux au lancement du Monteur.
pub static VAAPI_AVEC_FILTRE_ECHOUE: AtomicBool = AtomicBool::new(false);

/// L'encodeur à prendre pour un rendu qui a un filtre d'image (`Prereglage.image`, un réel) : comme
/// `encodeur_du_poste`, sauf si la carte a déjà échoué cette séance sur un filtre — x264 d'office alors,
/// sans même l'essayer.
pub fn encodeur_pour_filtre(image_filtre: bool) -> Encodeur {
    if image_filtre && VAAPI_AVEC_FILTRE_ECHOUE.load(Ordering::Relaxed) { Encodeur::X264 } else { encodeur_du_poste() }
}

/// Le rendu de la carte a échoué : x264 désormais, sur ce poste.
pub fn retenir_x264() {
    let _ = std::fs::write(chemin_retenu(), Encodeur::X264.nom());
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Le choix retenu est repris sans essai ; sans lui (ou illisible), le premier candidat qui marche, et il faut le
    /// retenir ; aucun ne marche : x264.
    #[test]
    fn l_encodeur_essaye_puis_retenu() {
        let mut essais = Vec::new();
        assert_eq!(choisir(Some("h264_vaapi\n"), |e| { essais.push(e); true }), (Encodeur::Vaapi, false));
        assert_eq!(choisir(Some("libx264"), |_| true), (Encodeur::X264, false), "x264 retenu après un échec : plus d'essai");
        assert!(essais.is_empty(), "rien d'essayé quand c'est retenu");
        let second = Encodeur::candidats()[1];
        assert_eq!(choisir(None, |e| e == second), (second, true));
        assert_eq!(choisir(Some("charabia"), |e| e == second), (second, true));
        assert_eq!(choisir(None, |_| false), (Encodeur::X264, true), "rien ne marche : x264, retenu");
    }

    /// H264_VAAPI ÉCHOUE SYSTÉMATIQUEMENT SUR LE CHEMIN D'UN RÉEL (11/12/2026, son recadrage vertical) : mémorisé
    /// pour la séance (pas sur le disque), un AUTRE réel prend x264 d'office, sans même la réessayer. Sabotage :
    /// ignorer `VAAPI_AVEC_FILTRE_ECHOUE` dans `encodeur_pour_filtre` fait échouer cette assertion.
    #[test]
    fn un_filtre_qui_a_deja_fait_echouer_la_carte_ne_la_retente_plus() {
        VAAPI_AVEC_FILTRE_ECHOUE.store(true, Ordering::Relaxed);
        assert_eq!(encodeur_pour_filtre(true), Encodeur::X264, "mémorisé : x264 sans même essayer");
        VAAPI_AVEC_FILTRE_ECHOUE.store(false, Ordering::Relaxed);
    }

    /// x264 garde ses réglages d'avant ; un encodeur de la carte vise un débit ; VAAPI veut son périphérique et ses
    /// images dans la carte.
    #[test]
    fn les_arguments_de_chaque_encodeur() {
        assert_eq!(
            Encodeur::X264.arguments("18", "medium", 0),
            ["-c:v", "libx264", "-crf", "18", "-preset", "medium", "-pix_fmt", "yuv420p", "-movflags", "+faststart"].map(String::from)
        );
        let v = Encodeur::Vaapi.arguments("18", "medium", 17_000_000);
        assert_eq!(&v[..4], ["-c:v", "h264_vaapi", "-b:v", "17000000"].map(String::from));
        assert!(v.windows(2).any(|w| w == ["-maxrate", "34000000"]));
        assert!(!v.contains(&"-pix_fmt".to_string()), "VAAPI prend ses images en nv12 dans la carte");
        assert_eq!(Encodeur::Vaapi.avant_entrees()[0], "-vaapi_device");
        assert_eq!(Encodeur::Vaapi.filtre(), Some("format=nv12,hwupload"));
        assert!(Encodeur::Nvenc.avant_entrees().is_empty() && Encodeur::Nvenc.filtre().is_none());
        let essai = Encodeur::Vaapi.commande_essai();
        assert!(essai.iter().position(|a| a == "-vaapi_device").unwrap() < essai.iter().position(|a| a == "-i").unwrap());
        assert_eq!(Encodeur::depuis_nom("h264_nvenc"), Some(Encodeur::Nvenc));
        assert_eq!(Encodeur::Vaapi.pour_la_taille(64, 48), Encodeur::X264, "trop petit pour la carte");
        assert_eq!(Encodeur::Vaapi.pour_la_taille(1920, 1200), Encodeur::Vaapi);
    }

    /// Le débit suit la taille de sortie : 1920 × 1200 à 30 i/s, 17 Mb/s ; le Brouillon en 720p, bien moins.
    #[test]
    fn le_debit_suit_la_sortie() {
        assert_eq!(debit(1920, 1200, 30.0, None, false), 17_280_000);
        assert_eq!(debit(1920, 1200, 30.0, Some("scale=-2:720:flags=bilinear"), true), (1152.0 * 720.0 * 30.0 * 0.08) as u64);
        assert_eq!(debit(1920, 1080, 30.0, Some("scale=-2:1440:flags=lanczos"), false), (2560.0 * 1440.0 * 30.0 * 0.25) as u64);
        assert_eq!(debit(1920, 1080, 30.0, Some("crop=ih*9/16:ih,scale=1080:1920:flags=lanczos"), false), (1920.0 * 1080.0 * 30.0 * 0.25) as u64);
    }
}

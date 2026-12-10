//! Filmer l'écran sans OBS : `gpu-screen-recorder` passe par le portail de KDE, le même dialogue
//! qu'OBS pour choisir la fenêtre. La vidéo s'écrit sous un nom `.partiel` que la liste ignore,
//! puis prend le nom daté d'OBS à l'instant de sa première image : le calage des gestes en dépend.
//!
//! Le micro de la Scarlett n'arrive que sur le canal gauche. Bureau et micro s'enregistrent donc sur
//! deux pistes, et ffmpeg les mêle à l'arrêt, le micro des deux côtés (`GRAPHE_SON`).
//!
//! Dès la première image, l'enregistrement se met en pause le temps de trois bips : la prise démarre
//! trois secondes après le choix de la fenêtre, sans que le décompte soit filmé.
//!
//! DEUX ÉCRANS (07/12/2026, `docs/deux-ecrans.md`) : Filmer VerdierCAM, quand plusieurs écrans sont branchés, filme
//! chacun à part, par son nom (`-w DP-1`), sans la boîte du portail ; le son va avec le premier. À l'arrêt, une seule
//! vidéo se colle, qui suit la souris (`noyau::ecrans`), et les écrans bruts sont rangés dans `écrans/`.
//!
//! L'ÉCRAN ENTIER (08/12/2026, `docs/quinze-idees.md`, idée 16) : avec un seul écran aussi, l'écran entier, par son nom.
//! Pendant la prise, KWin dit toutes les demi-secondes où sont la fenêtre de VerdierCAM et la souris
//! (`place_kwin::SuiviPlace`) ; ces relevés sont rangés à côté de la prise (`place <prise>.jsonl`), et le journal des
//! gestes y est traduit dans le repère de l'écran (`gestes <prise> écran entier.jsonl`).
//!
//! FENÊTRE SEULE OU ÉCRAN ENTIER (10/12/2026, `docs/chantiers/fenetre-ou-ecran.md`) : le choix à côté de Filmer.
//! En fenêtre seule, le portail filme la fenêtre de VerdierCAM, un ou deux écrans, sans KWin : son bloc-notes posé
//! par-dessus n'est pas filmé. `filmer_verdiercam` décide.

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

#[cfg(target_os = "linux")]
use crate::place_kwin::SuiviPlace;

/// Ailleurs que sous Linux, pas de KWin : rien ne se relève.
#[cfg(not(target_os = "linux"))]
#[allow(dead_code)]
struct SuiviPlace {
    fichier: PathBuf,
}

#[cfg(not(target_os = "linux"))]
impl SuiviPlace {
    fn arreter(&mut self) {}
}

/// Le décompte avant la première image gardée.
const DECOMPTE: f64 = 3.0;
/// Sous ce niveau, le micro passe pour muet : le bruit de fond de la Scarlett est sous −55 dB.
const SEUIL_MUET: f32 = -45.0;

pub struct Capture {
    enfant: Child,
    micro: Option<media::sons::Micro>,
    /// La pause du décompte : son début, et ce qu'elle a duré une fois finie.
    decompte: Option<Instant>,
    decale: f64,
    avec_decompte: bool,
    partiel: PathBuf,
    dossier: PathBuf,
    debut: Option<Instant>,
    /// Le lancement de l'enregistreur : le temps passé à attendre le choix de la fenêtre se compte d'ici.
    lancee: Instant,
    /// Les secondes filmées, figées à l'arrêt.
    pub duree: Option<f64>,
    stoppee: bool,
    /// L'arrêt demandé, et les relances déjà faites (SIGTERM, puis SIGKILL) si l'enregistreur ne répond pas.
    arret: Option<Instant>,
    relances: u8,
    fini: bool,
    derniere_ligne: Arc<Mutex<String>>,
    /// La mise au propre du son, en fond : elle dure quelques secondes sur une longue prise.
    travail: Option<(Receiver<Fin>, JoinHandle<()>)>,
    /// Le nom du premier écran quand on en filme plusieurs, et les enregistreurs des autres.
    premier: Option<String>,
    autres: Vec<Autre>,
    /// Les relevés de KWin pendant la prise (idée 16).
    suivi: Option<SuiviPlace>,
    /// La boîte de KDE qui ne vient pas : déjà dite pour cette prise.
    boite_kde_dite: bool,
    /// L'image regardée pendant la prise : figée alors que les gestes arrivent ?
    veille: Option<VeilleImage>,
    /// L'image est figée : à dire une fois.
    figee_a_dire: bool,
}

/// L'IMAGE FIGÉE, VUE PENDANT LA PRISE (10/12/2026, deuxième essai de Christophe : deux prises figées de la première à
/// la dernière image, 75 et 221 s, sans que rien ne le dise). L'enregistreur écrit son MP4 par fragments
/// (`+hybrid_fragmented`, une image clé toutes les 2 s environ) : la prise se lit pendant qu'elle s'écrit. Mesuré le
/// 10/12 sur ce poste, l'écran filmé : lisible après 2 à 4 s. Ses lignes « damage fps » n'en disent rien (sur un écran,
/// toujours égales à « update fps »). Alors, de temps en temps au début de la prise, les images clés de la vidéo
/// partielle sont relues en petit et en gris ; et le dossier des gestes dit si l'on travaille dans VerdierCAM (ses
/// journaux grandissent, souris comprise). Image immobile et gestes qui arrivent : la prise filme autre chose que ce
/// qu'on fait.
struct VeilleImage {
    gestes: PathBuf,
    /// Le premier regard, après ce temps filmé, puis un regard tous les `pas`, jusqu'à `fin`.
    premier: Duration,
    pas: Duration,
    fin: Duration,
    /// La taille des journaux de gestes au début de la prise.
    gestes_au_debut: Option<u64>,
    prochain: Option<Instant>,
    /// Les changements de chaque vidéo partielle, un écran par vidéo.
    regard: Option<Receiver<Vec<Vec<usize>>>>,
    finie: bool,
}

/// La taille des images relues : 160 × 100, en gris.
const REGARD_L: usize = 160;
const REGARD_H: usize = 100;
/// Un point a changé d'une image clé à la suivante au-delà de cet écart (0–255). Le bruit de l'encodeur sur une image
/// immobile reste de quelques niveaux ; le curseur qui se déplace sur la fenêtre filmée change quelques points de
/// bien plus.
const ECART_NET: u8 = 24;

/// Ce qu'un regard sur la prise conclut.
#[derive(Debug, PartialEq, Eq)]
pub enum Regard {
    /// Pas encore assez d'images, ou rien ne se passe dans VerdierCAM : on regardera encore.
    Attendre,
    /// L'image bouge : la prise filme bien quelque chose de vivant.
    Bouge,
    /// L'image n'a pas bougé alors que les gestes arrivent.
    Figee,
}

/// `changements` : les points nettement changés d'une image clé à la suivante, depuis le début de la prise ;
/// `gestes_arrives` : les journaux de VerdierCAM ont grandi depuis le début. Quatre images clés au moins pour juger
/// (6 s environ).
pub fn regarder(changements: &[usize], gestes_arrives: bool) -> Regard {
    if changements.len() < 3 {
        Regard::Attendre
    } else if changements.iter().any(|&n| n > 0) {
        Regard::Bouge
    } else if gestes_arrives {
        Regard::Figee
    } else {
        Regard::Attendre
    }
}

/// PLUSIEURS ÉCRANS (relecture de l'orchestrateur, 10/12/2026) : en écran entier avec deux écrans, chaque écran a sa
/// vidéo. VerdierCAM sur l'un, un document immobile sur l'autre : un seul qui bouge, la prise est vivante. Figée,
/// seulement si toutes le sont.
pub fn regarder_les_ecrans(vues: &[Vec<usize>], gestes_arrives: bool) -> Regard {
    let regards: Vec<Regard> = vues.iter().map(|v| regarder(v, gestes_arrives)).collect();
    if regards.contains(&Regard::Bouge) {
        Regard::Bouge
    } else if !regards.is_empty() && regards.iter().all(|r| *r == Regard::Figee) {
        Regard::Figee
    } else {
        Regard::Attendre
    }
}

/// Les points nettement changés d'une image à la suivante, dans des images grises de `REGARD_L` × `REGARD_H` mises bout
/// à bout.
pub fn changements(octets: &[u8]) -> Vec<usize> {
    let taille = REGARD_L * REGARD_H;
    let images: Vec<&[u8]> = octets.chunks_exact(taille).collect();
    images.windows(2).map(|p| p[0].iter().zip(p[1]).filter(|(a, b)| a.abs_diff(**b) > ECART_NET).count()).collect()
}

/// La taille de tous les journaux de gestes du dossier : elle grandit quand on travaille dans VerdierCAM.
fn taille_des_gestes(gestes: &Path) -> u64 {
    std::fs::read_dir(gestes)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter(|e| e.file_name().to_str().is_some_and(|n| n.starts_with("gestes ") && n.ends_with(".jsonl")))
        .filter_map(|e| e.metadata().ok())
        .map(|m| m.len())
        .sum()
}

/// Les changements entre les images clés de la vidéo partielle ; vide si elle ne se lit pas encore.
fn changements_de(video: &Path) -> Vec<usize> {
    noyau::systeme::commande("ffmpeg")
        .args(["-v", "error", "-skip_frame", "nokey", "-i"])
        .arg(video)
        .args(["-an", "-fps_mode", "passthrough", "-vf", &format!("scale={REGARD_L}:{REGARD_H},format=gray"), "-f", "rawvideo", "-"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map(|s| changements(&s.stdout))
        .unwrap_or_default()
}

/// Un écran filmé en plus du premier : sans son, collé à l'arrêt.
struct Autre {
    enfant: Child,
    partiel: PathBuf,
    nom: String,
}

/// Le programme qui filme l'écran (`MONTEUR2_ECRAN` le remplace pour les contrôles).
fn enregistreur() -> std::ffi::OsString {
    std::env::var_os("MONTEUR2_ECRAN").unwrap_or_else(|| "gpu-screen-recorder".into())
}

/// Les écrans branchés, par leur nom pour le système (`DP-1`), tels que l'enregistreur sait les filmer sans le portail.
///
/// LES CAMÉRAS NE SONT PAS DES ÉCRANS (10/12/2026) : l'enregistreur liste aussi chaque mode de la webcam
/// (`/dev/video0|2304x1536@2hz|yuyv`, 129 lignes pour la C920 de l'atelier). Prises pour des écrans, elles faisaient
/// croire à 130 écrans, et Filmer en écran entier aurait lancé un enregistreur par ligne.
pub fn ecrans_branches() -> Vec<String> {
    let Ok(s) = noyau::systeme::commande(enregistreur()).arg("--list-capture-options").stdin(Stdio::null()).stderr(Stdio::null()).output() else {
        return Vec::new();
    };
    String::from_utf8_lossy(&s.stdout)
        .lines()
        .filter_map(|l| l.split_once('|'))
        .map(|(nom, _)| nom.trim().to_string())
        .filter(|nom| !nom.is_empty() && !nom.starts_with("/dev/"))
        .collect()
}

/// L'enregistreur d'un écran (`w` : son nom, ou `portal`) ; `son` : le bureau et le micro, sur deux pistes.
fn commande_enregistreur(w: &str, son: bool) -> Command {
    let mut commande = noyau::systeme::commande(enregistreur());
    commande.args(["-w", w, "-f", "30", "-cursor", "yes", "-c", "mp4"]);
    if son {
        commande.args(["-ac", "aac", "-ab", "192", "-a", "default_output", "-a", "default_input"]);
    }
    commande.args(["-write-first-frame-ts", "yes"]);
    commande
}

pub enum Fin {
    /// La prise, et l'heure murale de son instant 0 (la webcam s'y cale).
    Prise(PathBuf, f64),
    Annulee,
    Erreur(String),
}

fn signal(enfant: &Child, nom: &str) {
    let _ = Command::new("kill").arg(nom).arg(enfant.id().to_string()).stdout(Stdio::null()).stderr(Stdio::null()).status();
}

fn horodatage_du(partiel: &Path) -> PathBuf {
    let mut nom = partiel.as_os_str().to_os_string();
    nom.push(".ts");
    PathBuf::from(nom)
}

/// Les deux canaux du micro vont des deux côtés, quelle que soit l'entrée de la carte ; le bureau
/// s'y ajoute sans être baissé.
const GRAPHE_SON: &str = "[0:a:1]pan=stereo|c0=c0+c1|c1=c0+c1[voix];[0:a:0][voix]amix=inputs=2:normalize=0:duration=longest[son]";

/// Une piste son stéréo à partir des deux : la vidéo est recopiée telle quelle.
fn meler_le_son(brut: &Path, sortie: &Path) -> Result<(), String> {
    let s = noyau::systeme::commande("ffmpeg")
        .args(["-v", "error", "-y", "-i"])
        .arg(brut)
        .args(["-filter_complex", GRAPHE_SON, "-map", "0:v", "-map", "[son]", "-c:v", "copy", "-c:a", "aac", "-b:a", "192k"])
        .arg(sortie)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| e.to_string())?;
    if s.status.success() {
        Ok(())
    } else {
        let _ = std::fs::remove_file(sortie);
        Err(String::from_utf8_lossy(&s.stderr).lines().last().unwrap_or("ffmpeg a échoué").to_string())
    }
}

impl Capture {
    /// `jeton` : où le portail garde la fenêtre choisie, pour ne pas la redemander. `None` : le
    /// dialogue s'ouvre. Filmer passe `None` depuis le 23/11/2026 (la fenêtre se choisit à chaque fois) ; Filmer
    /// VerdierCAM passe le sien depuis le 25/11/2026 (`portail-verdiercam`), pour filmer sans rien demander.
    /// `avec_decompte` : les trois bips avant de filmer.
    pub fn lancer(dossier: &Path, jeton: Option<&Path>, avec_decompte: bool) -> Result<Self, String> {
        let mut commande = commande_enregistreur("portal", true);
        match jeton {
            Some(j) => commande.args(["-restore-portal-session", "yes", "-portal-session-token-filepath"]).arg(j),
            None => commande.args(["-restore-portal-session", "no"]),
        };
        Self::demarrer(dossier, commande, avec_decompte)
    }

    /// Chaque écran à part, par son nom, sans la boîte du portail ; le son va avec le premier.
    pub fn lancer_ecrans(dossier: &Path, noms: &[String], avec_decompte: bool) -> Result<Self, String> {
        let [premier, suivants @ ..] = noms else { return Err("aucun écran à filmer".into()) };
        let mut capture = Self::demarrer(dossier, commande_enregistreur(premier, true), avec_decompte)?;
        capture.premier = Some(premier.clone());
        for nom in suivants {
            let partiel = capture.partiel.with_file_name(format!("{} {nom}.partiel.mp4", capture.partiel.file_stem().unwrap_or_default().to_string_lossy().trim_end_matches(".partiel")));
            let enfant = commande_enregistreur(nom, false)
                .arg("-o")
                .arg(&partiel)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|e| format!("gpu-screen-recorder n'a pas pu filmer {nom} : {e}"))?;
            capture.autres.push(Autre { enfant, partiel, nom: nom.clone() });
        }
        Ok(capture)
    }

    /// LA PLACE NOTÉE PENDANT LA PRISE (idée 16) : KWin dit toutes les demi-secondes où sont la fenêtre de VerdierCAM
    /// et la souris ; `premier` est le relevé du clic.
    #[cfg(target_os = "linux")]
    pub fn noter_la_place(&mut self, premier: Option<noyau::ecrans::Releve>) {
        let mut nom = self.partiel.as_os_str().to_os_string();
        nom.push(".place.jsonl");
        self.suivi = Some(SuiviPlace::lancer(PathBuf::from(nom), premier));
    }

    fn demarrer(dossier: &Path, mut commande: Command, avec_decompte: bool) -> Result<Self, String> {
        let partiel = dossier.join(format!("capture {}.partiel.mp4", noyau::maintenant().replace([':', '/'], "-")));
        let mut enfant = commande
            .arg("-o")
            .arg(&partiel)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("gpu-screen-recorder n'a pas pu être lancé : {e}"))?;
        // Le tuyau se vide en fond : plein, il bloquerait l'enregistrement.
        let derniere_ligne = Arc::new(Mutex::new(String::new()));
        if let Some(sortie) = enfant.stderr.take() {
            let ligne = derniere_ligne.clone();
            std::thread::spawn(move || {
                for l in BufReader::new(sortie).lines().map_while(Result::ok) {
                    if !l.contains("update fps")
                        && let Ok(mut d) = ligne.lock()
                    {
                        *d = l;
                    }
                }
            });
        }
        Ok(Self { enfant, partiel, dossier: dossier.to_path_buf(), micro: media::sons::Micro::lancer(SEUIL_MUET), decompte: None, decale: 0.0, avec_decompte, debut: None, lancee: Instant::now(), duree: None, stoppee: false, arret: None, relances: 0, fini: false, derniere_ligne, travail: None, premier: None, autres: Vec::new(), suivi: None, boite_kde_dite: false, veille: None, figee_a_dire: false })
    }

    /// Le même signal à tous les enregistreurs.
    fn signaler(&self, nom: &str) {
        signal(&self.enfant, nom);
        for a in &self.autres {
            signal(&a.enfant, nom);
        }
    }

    fn tuer(&mut self) {
        let _ = self.enfant.kill();
        for a in &mut self.autres {
            let _ = a.enfant.kill();
        }
    }

    /// Chaque enregistreur a sa première image : le décompte peut commencer pour tous en même temps.
    fn premieres_images(&self) -> bool {
        horodatage_du(&self.partiel).exists() && self.autres.iter().all(|a| horodatage_du(&a.partiel).exists())
    }

    /// Les secondes passées à attendre le choix de la fenêtre dans le dialogue du portail ; `None` une fois choisie,
    /// arrêtée ou finie.
    pub fn attente_du_choix(&self) -> Option<f64> {
        let attend = self.debut.is_none() && self.decompte.is_none() && !self.stoppee && !self.fini && self.arret.is_none();
        attend.then(|| self.lancee.elapsed().as_secs_f64())
    }

    /// LA BOÎTE DE KDE QUI NE VIENT PAS (27/11/2026 ; 10/12/2026 pour la fenêtre seule) : vrai une seule fois par prise,
    /// quand un enregistrement par le portail attend le choix de la fenêtre depuis `seuil` secondes. La veille portait
    /// sur le texte du message (« Choisis la fenêtre à filmer. ») ; Filmer VerdierCAM en fenêtre seule passe par le
    /// portail avec son propre message, et elle ne s'y déclenchait plus. Un écran filmé par son nom n'a pas de boîte.
    pub fn boite_kde_en_retard(&mut self, seuil: f64) -> bool {
        if self.premier.is_some() || self.boite_kde_dite {
            return false;
        }
        let en_retard = self.attente_du_choix().is_some_and(|s| s >= seuil);
        self.boite_kde_dite = en_retard;
        en_retard
    }

    /// Regarder l'image au début de la prise : figée alors que les gestes de VerdierCAM arrivent dans `gestes`, elle se
    /// dit (`image_figee`). Le premier regard à 8 s de prise, puis toutes les 5 s, jusqu'à 60 s.
    pub fn veiller_l_image(&mut self, gestes: PathBuf) {
        self.veiller_l_image_avec(gestes, Duration::from_secs(8), Duration::from_secs(5), Duration::from_secs(60));
    }

    fn veiller_l_image_avec(&mut self, gestes: PathBuf, premier: Duration, pas: Duration, fin: Duration) {
        self.veille = Some(VeilleImage { gestes, premier, pas, fin, gestes_au_debut: None, prochain: None, regard: None, finie: false });
    }

    /// La prise passe par le portail (la fenêtre choisie dans la boîte de KDE), pas par le nom d'un écran.
    pub fn par_le_portail(&self) -> bool {
        self.premier.is_none()
    }

    /// L'image de la prise est figée alors qu'on travaille dans VerdierCAM : vrai une seule fois.
    pub fn image_figee(&mut self) -> bool {
        std::mem::take(&mut self.figee_a_dire)
    }

    /// Un tour de la veille de l'image : appelé par `suivre`.
    fn veiller(&mut self) {
        let (Some(debut), Some(v)) = (self.debut, self.veille.as_mut()) else { return };
        if v.finie || self.stoppee {
            return;
        }
        let gestes_au_debut = *v.gestes_au_debut.get_or_insert_with(|| taille_des_gestes(&v.gestes));
        let prochain = *v.prochain.get_or_insert(debut + v.premier);
        if let Some(recu) = &v.regard {
            // Le fil du regard parti sans rien dire : un regard vide, on regardera encore.
            let vues = match recu.try_recv() {
                Ok(vues) => vues,
                Err(mpsc::TryRecvError::Empty) => return,
                Err(mpsc::TryRecvError::Disconnected) => Vec::new(),
            };
            v.regard = None;
            match regarder_les_ecrans(&vues, taille_des_gestes(&v.gestes) > gestes_au_debut) {
                Regard::Bouge => v.finie = true,
                Regard::Figee => {
                    v.finie = true;
                    self.figee_a_dire = true;
                }
                Regard::Attendre if debut.elapsed() >= v.fin => v.finie = true,
                Regard::Attendre => v.prochain = Some(Instant::now() + v.pas),
            }
            return;
        }
        if Instant::now() >= prochain {
            let (envoi, recu) = mpsc::channel();
            let partiels: Vec<PathBuf> = std::iter::once(self.partiel.clone()).chain(self.autres.iter().map(|a| a.partiel.clone())).collect();
            std::thread::spawn(move || {
                let _ = envoi.send(partiels.iter().map(|p| changements_de(p)).collect::<Vec<_>>());
            });
            v.regard = Some(recu);
        }
    }

    /// Les secondes filmées ; `None` tant que la fenêtre n'est pas choisie.
    pub fn temps(&self) -> Option<f64> {
        self.debut.map(|d| d.elapsed().as_secs_f64())
    }

    /// Le crête du micro, en dB.
    pub fn niveau(&self) -> Option<f32> {
        self.micro.as_ref().map(media::sons::Micro::niveau)
    }

    /// Le micro ne donne plus rien depuis 5 s.
    pub fn micro_muet(&self) -> bool {
        self.micro.as_ref().is_some_and(|m| m.muet_depuis() > Duration::from_secs(5))
    }

    /// Les secondes qu'il reste avant de filmer pour de bon.
    pub fn decompte_restant(&self) -> Option<u32> {
        if self.debut.is_some() {
            return None;
        }
        self.decompte.map(|d| (DECOMPTE - d.elapsed().as_secs_f64()).ceil().max(1.0) as u32)
    }

    /// Le programme a fini, le son se met au propre.
    pub fn en_finition(&self) -> bool {
        self.travail.is_some()
    }

    /// SIGINT : gpu-screen-recorder termine son fichier en 0,1 s environ.
    ///
    /// L'ENREGISTREUR QUI NE RÉPOND PLUS (08/11/2026, Christophe : VerdierCAM fermé aussitôt la prise lancée, « je n'ai pas
    /// possibilité d'arrêter l'enregistrement du Monteur ») : le bouton envoyait SIGINT une fois, puis plus rien — un
    /// programme resté sourd gardait « Arrêter » à l'écran pour toujours. `suivre` relance : SIGTERM après 3 s, SIGKILL
    /// après 6 s ; un second clic force tout de suite.
    pub fn arreter(&mut self) {
        if !self.stoppee {
            self.stoppee = true;
            self.arret = Some(Instant::now());
            self.signaler("-INT");
        } else if !self.fini {
            self.relances = 2;
            self.tuer();
        }
    }

    /// L'arrêt est demandé, le programme tourne encore.
    pub fn en_arret(&self) -> bool {
        self.stoppee && !self.fini
    }

    /// À appeler à chaque tour ; `Some` une seule fois, quand le programme a fini.
    pub fn suivre(&mut self) -> Option<Fin> {
        if let Some((recu, _)) = &self.travail {
            return recu.try_recv().ok();
        }
        if !self.avec_decompte && self.debut.is_none() && !self.stoppee && self.premieres_images() {
            self.debut = Some(Instant::now());
        }
        if self.avec_decompte && self.decompte.is_none() && !self.stoppee && self.premieres_images() {
            self.signaler("-USR2");
            self.decompte = Some(Instant::now());
            std::thread::spawn(|| media::sons::jouer_des_bips(&[660.0, 660.0, 990.0]));
        }
        if let (None, Some(d)) = (self.debut, self.decompte)
            && d.elapsed().as_secs_f64() >= DECOMPTE
            && !self.stoppee
        {
            self.signaler("-USR2");
            self.decale = d.elapsed().as_secs_f64();
            self.debut = Some(Instant::now());
        }
        self.veiller();
        if let Some(a) = self.arret {
            let ecoule = a.elapsed().as_secs_f64();
            if ecoule >= 3.0 && self.relances == 0 {
                self.relances = 1;
                self.signaler("-TERM");
            } else if ecoule >= 6.0 && self.relances == 1 {
                self.relances = 2;
                self.tuer();
            }
        }
        let etat = self.enfant.try_wait().ok()??;
        self.fini = true;
        self.micro = None;
        self.duree = self.temps();
        // Arrêté avant la fin du décompte : rien n'a été filmé.
        if self.debut.is_none() {
            let _ = std::fs::remove_file(horodatage_du(&self.partiel));
        }
        let (partiel, dossier, stoppee, reussi, decale) = (self.partiel.clone(), self.dossier.clone(), self.stoppee, etat.success(), self.decale);
        let ligne = self.derniere_ligne.lock().map(|l| l.clone()).unwrap_or_default();
        let (premier, autres, suivi) = (self.premier.clone(), std::mem::take(&mut self.autres), self.suivi.take());
        let (envoi, recu) = mpsc::channel();
        let fil = std::thread::spawn(move || {
            let place = arreter_le_suivi(suivi);
            let _ = envoi.send(conclure(&partiel, &dossier, stoppee, reussi, decale, &ligne, premier, autres, place));
        });
        self.travail = Some((recu, fil));
        None
    }
}

/// Les autres enregistreurs, arrêtés avec le premier, finissent leur fichier : (nom, vidéo, heure de la première image).
fn attendre_les_autres(autres: Vec<Autre>) -> Vec<(String, PathBuf, Option<f64>)> {
    autres
        .into_iter()
        .map(|mut a| {
            let limite = Instant::now() + Duration::from_secs(6);
            while !matches!(a.enfant.try_wait(), Ok(Some(_))) {
                if Instant::now() >= limite {
                    let _ = a.enfant.kill();
                    let _ = a.enfant.wait();
                    break;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            let ts = horodatage_du(&a.partiel);
            let premiere = std::fs::read_to_string(&ts).ok().and_then(|t| noyau::videos::lire_premiere_image(&t));
            let _ = std::fs::remove_file(&ts);
            (a.nom, a.partiel, premiere)
        })
        .collect()
}

fn sonder(video: &Path) -> Option<noyau::videos::Infos> {
    let commande = noyau::videos::commande_sonder(video);
    let sortie = noyau::systeme::commande(&commande[0]).args(&commande[1..]).stdin(Stdio::null()).output().ok()?;
    noyau::videos::lire_infos(&String::from_utf8_lossy(&sortie.stdout)).ok()
}

/// La prise de plusieurs écrans : les écrans bruts vont dans `écrans/`, à côté, et `cible` devient la vidéo qui suit la
/// souris, le journal de VerdierCAM traduit posé à côté d'elle. Un seul écran utilisable : il reste la prise.
fn coller_les_ecrans(cible: &Path, instant: f64, decale: f64, premier: &str, autres: Vec<(String, PathBuf, Option<f64>)>, releves: &[noyau::ecrans::Releve]) -> Result<(), String> {
    use noyau::ecrans::{self, Source};
    let nom = cible.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let rangement = cible.with_file_name("écrans");
    std::fs::create_dir_all(&rangement).map_err(|e| format!("{} : {e}", rangement.display()))?;
    let brut = rangement.join(format!("{nom} {premier}.mp4"));
    std::fs::rename(cible, &brut).map_err(|e| e.to_string())?;
    let remettre = |e: String| {
        let _ = std::fs::copy(&brut, cible);
        e
    };
    let infos = sonder(&brut).ok_or_else(|| remettre(format!("{} illisible", brut.display())))?;
    let mut sources = vec![Source { nom: premier.into(), chemin: brut.clone(), largeur: infos.largeur as u32, hauteur: infos.hauteur as u32, avance: 0.0 }];
    for (ecran, partiel, premiere) in autres {
        let Some(premiere) = premiere else {
            let _ = std::fs::remove_file(&partiel);
            continue;
        };
        let chemin = rangement.join(format!("{nom} {ecran}.mp4"));
        if std::fs::rename(&partiel, &chemin).is_err() {
            continue;
        }
        if let Some(i) = sonder(&chemin) {
            // La pause du décompte vaut pour tous : chaque écran commence `decale` après sa première image.
            sources.push(Source { nom: ecran, chemin, largeur: i.largeur as u32, hauteur: i.hauteur as u32, avance: instant - (premiere + decale) });
        }
    }
    if sources.len() < 2 {
        return std::fs::rename(&brut, cible).map_err(|e| e.to_string());
    }
    let journal = noyau::journal::trouver_journal(cible, infos.duree, &[noyau::systeme::donnees().join("gestes")]);
    let decalage = journal.as_ref().map_or(0.0, |j| j.debut - instant);
    let guides = ecrans::Guides { releves, instant, medaillon: medaillon_choisi() };
    ecrans::assembler(&sources, journal.as_ref(), decalage, infos.duree, cible, guides).map(|_| ()).map_err(remettre)
}

/// LES DEUX ÉCRANS ENSEMBLE, EN OPTION (idée 14) : la case du menu Fichier, gardée d'une fois sur l'autre par la
/// présence de ce fichier.
pub fn chemin_medaillon() -> PathBuf {
    noyau::systeme::donnees().join("medaillon")
}

/// L'autre écran en médaillon plutôt que la bascule ?
pub fn medaillon_choisi() -> bool {
    chemin_medaillon().exists()
}

/// FENÊTRE SEULE OU ÉCRAN ENTIER (10/12/2026, `docs/chantiers/fenetre-ou-ecran.md`). Christophe : « j'avais prévu de
/// mettre mon bloc-notes au-dessus de VerdierCAM […] si ça me filme tout l'écran, bah on va tout voir. »
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cadrage {
    /// La fenêtre de VerdierCAM par le portail : ce qui passe devant n'est pas filmé.
    FenetreSeule,
    /// L'écran entier où est VerdierCAM (idée 16) : le navigateur passé devant se voit.
    EcranEntier,
}

/// Le choix, gardé d'une prise à l'autre par la présence de ce fichier ; absent, l'écran entier.
pub fn chemin_fenetre_seule() -> PathBuf {
    noyau::systeme::donnees().join("fenetre-seule")
}

/// Le choix gardé dans `chemin` (`chemin_fenetre_seule`).
pub fn cadrage_garde(chemin: &Path) -> Cadrage {
    if chemin.exists() { Cadrage::FenetreSeule } else { Cadrage::EcranEntier }
}

/// Garde le choix dans `chemin`.
pub fn garder_cadrage(chemin: &Path, cadrage: Cadrage) -> std::io::Result<()> {
    match cadrage {
        Cadrage::FenetreSeule => {
            if let Some(d) = chemin.parent() {
                std::fs::create_dir_all(d)?;
            }
            std::fs::write(chemin, b"")
        }
        Cadrage::EcranEntier => match std::fs::remove_file(chemin) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        },
    }
}

/// Ce que Filmer VerdierCAM a lancé.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Filme {
    /// Plusieurs écrans, chacun en entier, collés à l'arrêt.
    Ecrans(Vec<String>),
    /// L'écran entier de VerdierCAM, par son nom.
    Ecran(String),
    /// Sa fenêtre seule, par le portail ; `monteur_oublie` : le jeton gardé reprenait la fenêtre du Monteur, il a été
    /// oublié et la boîte de KDE se rouvre ; `choix` : plusieurs VerdierCAM ouverts, la boîte se rouvre et voici
    /// laquelle choisir.
    Fenetre { monteur_oublie: bool, choix: Option<Choix> },
}

/// L'identité du Monteur pour le bureau (son `.desktop`, l'`app_id` de sa fenêtre).
const IDENTITE_MONTEUR: &str = "fr.atelierduverdier.Monteur2";

/// LE JETON QUI FILME LE MONTEUR (10/12/2026, Christophe, au premier essai de la fenêtre seule : « ça m'a enregistré en
/// fait la fenêtre du Monteur. Alors que j'avais l'application ouverte VerdierCAM »). Le jeton `portail-verdiercam`
/// reprend sans rien demander la fenêtre choisie la première fois, et KDE la retient par son application et son titre :
/// chez lui, « Monteur VerdierCAM », la fenêtre du Monteur, que la boîte de KDE liste à côté de « VerdierCAM ». Ce que
/// KDE garde pour un jeton (la table `screencast` du magasin des permissions) nomme l'application de chaque fenêtre, en
/// UTF-16 gros-boutiste (sérialisation de Qt) : l'identité du Monteur y dit que c'est lui qui serait filmé.
pub fn donnees_kde_visent_le_monteur(donnees: &[u8]) -> bool {
    let motif: Vec<u8> = IDENTITE_MONTEUR.encode_utf16().flat_map(u16::to_be_bytes).collect();
    donnees.windows(motif.len()).any(|w| w == motif)
}

/// Ce que KDE garde pour ce jeton, brut ; `None` sans réponse. `MONTEUR2_JETON_KDE` (les contrôles) : un fichier dont
/// les octets tiennent lieu de réponse.
fn donnees_kde_du_jeton(jeton: &str) -> Option<Vec<u8>> {
    if let Some(f) = std::env::var_os("MONTEUR2_JETON_KDE") {
        return std::fs::read(f).ok();
    }
    #[cfg(target_os = "linux")]
    {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().ok()?;
        rt.block_on(async {
            let bus = zbus::Connection::session().await.ok()?;
            let reponse = bus
                .call_method(
                    Some("org.freedesktop.impl.portal.PermissionStore"),
                    "/org/freedesktop/impl/portal/PermissionStore",
                    Some("org.freedesktop.impl.portal.PermissionStore"),
                    "Lookup",
                    &("screencast", jeton),
                )
                .await
                .ok()?;
            Some(reponse.data().bytes().to_vec())
        })
    }
    #[cfg(not(target_os = "linux"))]
    None
}

/// Le jeton gardé reprend la fenêtre du Monteur : il est oublié (la boîte de KDE se rouvrira). Vrai s'il l'a été.
pub fn oublier_un_jeton_du_monteur(jeton: &Path) -> bool {
    let Ok(texte) = std::fs::read_to_string(jeton) else { return false };
    let texte = texte.trim();
    if texte.is_empty() || !donnees_kde_du_jeton(texte).is_some_and(|d| donnees_kde_visent_le_monteur(&d)) {
        return false;
    }
    std::fs::remove_file(jeton).is_ok()
}

/// PLUSIEURS VERDIERCAM ET LA FENÊTRE SEULE (10/12/2026, deuxième essai de Christophe : deux prises figées de 75 et
/// 221 s ; « il y avait plusieurs sessions du logiciel VerdierCAM et j'ai pris la mauvaise »). La boîte de KDE les
/// liste par leur titre ; une fois choisie, KDE reprend la fenêtre par son application et son titre seulement
/// (xdg-desktop-portal-kde, `tryMatchWindows`), à titre égal la première de sa liste. Alors, plusieurs VerdierCAM
/// ouverts : le jeton est oublié, la boîte se rouvre à chaque prise, et le Monteur dit d'avance laquelle choisir, par
/// son titre (KWin le donne, avec le processus de chaque fenêtre). Le VerdierCAM suivi est celui dont le journal de
/// gestes a été écrit en dernier (`noyau::systeme::verdiercam_suivi`). Aucune fenêtre n'est touchée, rien n'est fermé.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choix {
    /// Combien de VerdierCAM sont ouverts.
    pub nombre: usize,
    /// Le titre de la fenêtre du VerdierCAM suivi ; `None` : KWin ne l'a pas dit, ou on ne sait pas lequel est suivi.
    pub titre: Option<String>,
    /// Une autre fenêtre de VerdierCAM porte le même titre : la boîte de KDE ne les distingue pas.
    pub meme_titre: bool,
}

/// `fenetres` : (processus, titre) de chaque fenêtre de VerdierCAM, selon KWin ; `suivi` : le processus suivi.
pub fn choix_parmi(fenetres: &[(u32, String)], nombre: usize, suivi: Option<u32>) -> Choix {
    let titre = suivi.and_then(|p| fenetres.iter().find(|f| f.0 == p)).map(|f| f.1.clone()).filter(|t| !t.trim().is_empty());
    let meme_titre = titre.as_ref().is_some_and(|t| fenetres.iter().filter(|f| &f.1 == t).count() >= 2);
    Choix { nombre, titre, meme_titre }
}

/// FILMER VERDIERCAM, SELON LE CADRAGE CHOISI. En écran entier : avec plusieurs écrans, chacun (la souris suivie par
/// KWin) ; avec un seul, l'écran où KWin voit VerdierCAM, sa place notée pendant la prise ; sans réponse de KWin, le
/// portail. En fenêtre seule : le portail, quel que soit le nombre d'écrans, et KWin n'est pas interrogé (l'image est
/// la fenêtre, les gestes y tombent tels que VerdierCAM les note). `jeton` : où le portail garde la fenêtre de VerdierCAM.
/// `ouverts` : les processus des VerdierCAM ouverts, `suivi` celui dont on note les gestes ; plusieurs en fenêtre
/// seule, la boîte de KDE se rouvre et `Choix` dit laquelle prendre.
pub fn filmer_verdiercam(dossier: &Path, cadrage: Cadrage, jeton: &Path, ouverts: &[u32], suivi: Option<u32>, avec_decompte: bool) -> Result<(Capture, Filme), String> {
    if cadrage == Cadrage::EcranEntier {
        let ecrans = ecrans_branches();
        if ecrans.len() >= 2 {
            #[allow(unused_mut)]
            let mut c = Capture::lancer_ecrans(dossier, &ecrans, avec_decompte)?;
            // La souris suivie par KWin, même hors de VerdierCAM (idée 16) ; le premier relevé vient du fil.
            #[cfg(target_os = "linux")]
            c.noter_la_place(None);
            return Ok((c, Filme::Ecrans(ecrans)));
        }
        // UN SEUL ÉCRAN, EN ENTIER (idée 16) : VerdierCAM qui démarre à peine, sans fenêtre encore : l'écran de la
        // souris ; les relevés trouveront sa fenêtre dès qu'elle paraît.
        #[cfg(target_os = "linux")]
        if let Some(r) = crate::place_kwin::releve()
            && let Some(ecran) = r.ecran.clone().or_else(|| r.ecran_souris.clone()).or_else(|| ecrans.first().cloned())
        {
            match Capture::lancer_ecrans(dossier, std::slice::from_ref(&ecran), avec_decompte) {
                Ok(mut c) => {
                    c.noter_la_place(Some(r));
                    return Ok((c, Filme::Ecran(ecran)));
                }
                Err(e) => eprintln!("écran de VerdierCAM non filmé ({e}) : le portail prend le relais"),
            }
        }
    }
    // En fenêtre seule seulement : l'écran entier qui retombe sur le portail (KWin muet) garde son jeton.
    let choix = (cadrage == Cadrage::FenetreSeule && ouverts.len() >= 2).then(|| {
        // KDE reprendrait l'un d'eux au hasard : le jeton oublié, la boîte se rouvre.
        let _ = std::fs::remove_file(jeton);
        #[cfg(target_os = "linux")]
        let fenetres = crate::place_kwin::releve().map(|r| r.fenetres_verdiercam).unwrap_or_default();
        #[cfg(not(target_os = "linux"))]
        let fenetres = Vec::new();
        choix_parmi(&fenetres, ouverts.len(), suivi)
    });
    let monteur_oublie = oublier_un_jeton_du_monteur(jeton);
    Capture::lancer(dossier, Some(jeton), avec_decompte).map(|c| (c, Filme::Fenetre { monteur_oublie, choix }))
}

/// Le suivi arrêté, son fichier complet ; `None` sans suivi.
fn arreter_le_suivi(suivi: Option<SuiviPlace>) -> Option<PathBuf> {
    let mut s = suivi?;
    s.arreter();
    Some(s.fichier.clone())
}

/// UN SEUL ÉCRAN FILMÉ EN ENTIER (idée 16) : le journal de VerdierCAM traduit dans le repère de cet écran, les gestes
/// décalés de la place de sa fenêtre, posé à côté de la prise ; l'analyse le trouve avant le journal brut.
fn poser_le_journal_ecran_entier(cible: &Path, instant: f64, ecran: &str, releves: &[noyau::ecrans::Releve]) -> Result<(), String> {
    use noyau::ecrans::{self, Source};
    let infos = sonder(cible).ok_or_else(|| format!("{} illisible", cible.display()))?;
    let Some(journal) = noyau::journal::trouver_journal(cible, infos.duree, &[noyau::systeme::donnees().join("gestes")]) else {
        return Ok(()); // pas de journal, rien à traduire
    };
    let source = Source { nom: ecran.into(), chemin: cible.to_path_buf(), largeur: infos.largeur as u32, hauteur: infos.hauteur as u32, avance: 0.0 };
    let traduit = noyau::rangement::pour_ecrire(cible, &ecrans::chemin_journal_ecran_entier(cible));
    let texte = ecrans::traduire_ecran_entier(&journal, journal.debut - instant, &source, infos.duree, releves);
    std::fs::write(&traduit, texte).map_err(|e| format!("{} : {e}", traduit.display()))
}

/// Les relevés de la prise rangés à côté d'elle (`place <prise>.jsonl`) ; un fichier vide s'en va.
fn ranger_les_releves(place: Option<PathBuf>, cible: &Path) -> Vec<noyau::ecrans::Releve> {
    let Some(f) = place else { return Vec::new() };
    let releves = noyau::ecrans::lire_releves(&std::fs::read_to_string(&f).unwrap_or_default());
    if releves.is_empty() || std::fs::rename(&f, noyau::rangement::pour_ecrire(cible, &noyau::ecrans::chemin_place(cible))).is_err() {
        let _ = std::fs::remove_file(&f);
    }
    releves
}

#[allow(clippy::too_many_arguments)]
fn conclure(partiel: &Path, dossier: &Path, stoppee: bool, reussi: bool, decale: f64, ligne: &str, premier: Option<String>, autres: Vec<Autre>, place: Option<PathBuf>) -> Fin {
    let autres = attendre_les_autres(autres);
    let ts = horodatage_du(partiel);
    // La pause du décompte n'est pas dans la vidéo : elle commence à la fin de cette pause.
    let premiere = std::fs::read_to_string(&ts).ok().and_then(|t| noyau::videos::lire_premiere_image(&t)).map(|t| t + decale);
    let _ = std::fs::remove_file(&ts);
    let Some(instant) = premiere else {
        let _ = std::fs::remove_file(partiel);
        if let Some(f) = &place {
            let _ = std::fs::remove_file(f);
        }
        for (_, p, _) in &autres {
            let _ = std::fs::remove_file(p);
        }
        // Le dialogue refermé sans choisir fait aussi sortir le programme en erreur.
        return if stoppee || ligne.is_empty() || ligne.contains("canceled") || ligne.contains("cancelled") {
            Fin::Annulee
        } else {
            Fin::Erreur(format!("Enregistrement impossible : {ligne}"))
        };
    };
    // Jamais par-dessus une prise : la seconde suivante si le nom est pris.
    let cible = (0..60)
        .map(|i| dossier.join(format!("{}.mp4", noyau::videos::nom_de_prise(instant + i as f64))))
        .find(|c| !c.exists());
    let Some(cible) = cible else {
        return Fin::Erreur(format!("Vidéo gardée sous {}", partiel.display()));
    };
    let releves = ranger_les_releves(place, &cible);
    if !reussi {
        return match std::fs::rename(partiel, &cible) {
            Ok(()) => Fin::Erreur(format!("Enregistrement interrompu : vérifie {}", cible.display())),
            Err(e) => Fin::Erreur(format!("Vidéo gardée sous {} : {e}", partiel.display())),
        };
    }
    let mixe = partiel.with_extension("son.partiel.mp4");
    let son = meler_le_son(partiel, &mixe);
    let source = if son.is_ok() { &mixe } else { partiel };
    if let Err(e) = std::fs::rename(source, &cible) {
        return Fin::Erreur(format!("Vidéo gardée sous {} : {e}", source.display()));
    }
    match son {
        Ok(()) => {
            let _ = std::fs::remove_file(partiel);
            match premier {
                Some(premier) if !autres.is_empty() => {
                    if let Err(e) = coller_les_ecrans(&cible, instant, decale, &premier, autres, &releves) {
                        return Fin::Erreur(format!("Les écrans n'ont pas pu être collés ({e}) : la prise garde le premier, {}", cible.display()));
                    }
                }
                // Un seul écran filmé en entier : ses gestes traduits, sans quoi les zooms tomberaient à côté.
                Some(premier) => {
                    if let Err(e) = poser_le_journal_ecran_entier(&cible, instant, &premier, &releves) {
                        eprintln!("journal de l'écran entier non traduit : {e}");
                    }
                }
                None => {}
            }
            Fin::Prise(cible, instant)
        }
        // La prise n'est pas perdue : ses deux pistes y sont, le rendu n'en lira que la première.
        Err(e) => Fin::Erreur(format!("Prise enregistrée mais son non mêlé ({e}) : {}", cible.display())),
    }
}

/// Le Monteur se ferme en filmant : la vidéo se termine quand même.
impl Drop for Capture {
    fn drop(&mut self) {
        if let Some((_, fil)) = self.travail.take() {
            let _ = fil.join();
            return;
        }
        if self.fini {
            return;
        }
        self.arreter();
        let limite = Instant::now() + Duration::from_secs(5);
        while Instant::now() < limite {
            if let Ok(Some(e)) = self.enfant.try_wait() {
                let ligne = self.derniere_ligne.lock().map(|l| l.clone()).unwrap_or_default();
                if self.debut.is_none() {
                    let _ = std::fs::remove_file(horodatage_du(&self.partiel));
                }
                let autres = std::mem::take(&mut self.autres);
                let place = arreter_le_suivi(self.suivi.take());
                conclure(&self.partiel, &self.dossier, self.stoppee, e.success(), self.decale, &ligne, self.premier.clone(), autres, place);
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    /// Les contrôles de ce module posent chacun leur faux enregistreur dans `MONTEUR2_ECRAN` : un à la fois.
    static ENREGISTREUR: Mutex<()> = Mutex::new(());

    /// VerdierCAM fermé pendant la prise (Christophe, 08/11/2026 : « je n'ai pas possibilité d'arrêter l'enregistrement du
    /// Monteur ») : un enregistreur qui ne répond plus à SIGINT doit quand même finir, sans quoi le bouton reste à
    /// « Arrêter » pour toujours. Un faux enregistreur qui ignore SIGINT le joue.
    #[test]
    fn un_enregistreur_sourd_finit_quand_meme() {
        let _un_seul = ENREGISTREUR.lock().unwrap_or_else(|e| e.into_inner());
        let dossier = std::env::temp_dir().join(format!("monteur-sourd-{}", std::process::id()));
        std::fs::create_dir_all(&dossier).unwrap();
        let faux = dossier.join("sourd.sh");
        std::fs::write(&faux, "#!/bin/sh\ntrap '' INT\nsleep 60\n").unwrap();
        Command::new("chmod").arg("+x").arg(&faux).status().unwrap();
        // SAFETY : les contrôles de ce module qui posent MONTEUR2_ECRAN passent un à la fois (ENREGISTREUR).
        unsafe { std::env::set_var("MONTEUR2_ECRAN", &faux) };
        let mut c = Capture::lancer(&dossier, None, false).unwrap();
        std::thread::sleep(Duration::from_millis(500));   // que le faux ait posé son « trap » : sinon SIGINT l'abat
        c.arreter();
        let limite = Instant::now() + Duration::from_secs(15);
        let mut fin = None;
        while fin.is_none() && Instant::now() < limite {
            fin = c.suivre();
            std::thread::sleep(Duration::from_millis(50));
        }
        let _ = std::fs::remove_dir_all(&dossier);
        assert!(fin.is_some(), "l'enregistreur sourd tourne encore 15 s après « Arrêter »");
    }

    /// Un faux enregistreur : il donne `ecrans` à `--list-capture-options`, suivis comme le vrai de la région et des
    /// modes d'une webcam, qui ne sont pas des écrans ; il note les arguments de chaque prise (une
    /// ligne par enregistreur lancé), sa première image tout de suite (la fenêtre choisie, pour le portail), puis à
    /// SIGINT une vidéo de 3 s, rouge, avec deux pistes de son.
    fn faux_enregistreur(dossier: &Path, ecrans: &[&str]) -> PathBuf {
        let faux = dossier.join("faux.sh");
        let liste: String = ecrans.iter().map(|e| format!("{e}|1920x1080\\n")).collect();
        std::fs::write(
            &faux,
            format!(
                r#"#!/bin/sh
if [ "$1" = "--list-capture-options" ]; then printf '{liste}region\n/dev/video0|2304x1536@2hz|yuyv\n/dev/video0|1920x1080@30hz|mjpeg\nportal\n'; exit 0; fi
echo "$@" >> "$(dirname "$0")/arguments"
o=""
while [ $# -gt 0 ]; do case "$1" in -o) o="$2"; shift;; esac; shift; done
fin=0
trap 'fin=1' INT
printf 'x\nx %s\n' "$(date +%s%6N)" > "$o.ts"
while [ $fin = 0 ]; do sleep 0.05; done
ffmpeg -v error -y -f lavfi -i color=c=red:s=192x108:r=30:d=3 -f lavfi -i sine=d=3 -f lavfi -i sine=f=880:d=3 -map 0 -map 1 -map 2 -c:v libx264 -c:a aac "$o"
"#
            ),
        )
        .unwrap();
        Command::new("chmod").arg("+x").arg(&faux).status().unwrap();
        faux
    }

    /// La prise filmée environ `secondes`, puis arrêtée : sa fin.
    fn filmer_puis_arreter(c: &mut Capture, secondes: f64) -> Option<Fin> {
        let limite = Instant::now() + Duration::from_secs(10);
        while c.temps().is_none() && Instant::now() < limite {
            assert!(c.suivre().is_none());
            std::thread::sleep(Duration::from_millis(50));
        }
        std::thread::sleep(Duration::from_secs_f64(secondes));
        c.arreter();
        let limite = Instant::now() + Duration::from_secs(60);
        let mut fin = None;
        while fin.is_none() && Instant::now() < limite {
            fin = c.suivre();
            std::thread::sleep(Duration::from_millis(50));
        }
        fin
    }

    /// Le faux KWin (`MONTEUR2_PLACE`) : VerdierCAM sur DP-1, pas agrandi.
    fn faux_kwin(dossier: &Path) -> PathBuf {
        let kwin = dossier.join("kwin.json");
        std::fs::write(&kwin, r#"{"fenetre":[100,50,1200,800],"plein":false,"ecran":"DP-1","ecran_rect":[0,0,1920,1080],"echelle":1,"souris":[10,10],"ecran_souris":"DP-1"}"#).unwrap();
        kwin
    }

    /// Les fichiers du dossier dont le nom contient `morceau`.
    fn noms_avec(dossier: &Path, morceau: &str) -> Vec<String> {
        walk(dossier).into_iter().filter(|n| n.contains(morceau)).collect()
    }

    fn walk(dossier: &Path) -> Vec<String> {
        let mut noms = Vec::new();
        for e in std::fs::read_dir(dossier).into_iter().flatten().filter_map(Result::ok) {
            let nom = e.file_name().to_string_lossy().into_owned();
            if e.path().is_dir() {
                noms.extend(walk(&e.path()).into_iter().map(|n| format!("{nom}/{n}")));
            }
            noms.push(nom);
        }
        noms
    }

    /// L'ÉCRAN ENTIER (idée 16), choisi à côté de Filmer : un faux enregistreur note ses arguments, un faux KWin
    /// (`MONTEUR2_PLACE`) dit où est VerdierCAM. L'écran est filmé par son nom, sans le portail, et les relevés pris
    /// pendant la prise finissent à côté d'elle, dans `place <prise>.jsonl`.
    #[test]
    #[cfg(target_os = "linux")]
    fn l_ecran_de_verdiercam_filme_et_sa_place_notee() {
        let _un_seul = ENREGISTREUR.lock().unwrap_or_else(|e| e.into_inner());
        let dossier = std::env::temp_dir().join(format!("monteur-ecran-entier-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dossier);
        std::fs::create_dir_all(&dossier).unwrap();
        let faux = faux_enregistreur(&dossier, &["DP-1"]);
        let kwin = faux_kwin(&dossier);
        // SAFETY : les contrôles de ce module qui posent MONTEUR2_ECRAN et MONTEUR2_PLACE passent un à la fois
        // (ENREGISTREUR).
        unsafe {
            std::env::set_var("MONTEUR2_ECRAN", &faux);
            std::env::set_var("MONTEUR2_PLACE", &kwin);
        }
        let jeton = dossier.join("portail-verdiercam");
        let (mut c, filme) = filmer_verdiercam(&dossier, Cadrage::EcranEntier, &jeton, &[7], Some(7), false).unwrap();
        let fin = filmer_puis_arreter(&mut c, 1.2); // deux ou trois relevés
        unsafe { std::env::remove_var("MONTEUR2_PLACE") };
        let arguments = std::fs::read_to_string(dossier.join("arguments")).unwrap_or_default();
        let prise = match fin {
            Some(Fin::Prise(p, _)) => p,
            Some(Fin::Erreur(e)) => panic!("{e}"),
            _ => panic!("pas de prise"),
        };
        let releves = noyau::ecrans::lire_releves(&std::fs::read_to_string(noyau::ecrans::chemin_place(&prise)).unwrap_or_default());
        let restes = noms_avec(&dossier, "partiel");
        let _ = std::fs::remove_dir_all(&dossier);
        assert_eq!(filme, Filme::Ecran("DP-1".into()));
        assert_eq!(arguments.lines().count(), 1, "un seul enregistreur : {arguments}");
        assert!(arguments.starts_with("-w DP-1 "), "l'écran par son nom : {arguments}");
        assert!(!arguments.contains("portal") && !arguments.contains("-region"), "{arguments}");
        assert!(releves.len() >= 3, "le relevé du clic et ceux de la prise : {releves:?}");
        assert!(releves.iter().all(|r| r.ecran.as_deref() == Some("DP-1") && r.fenetre == Some([100.0, 50.0, 1200.0, 800.0])), "{releves:?}");
        assert!(restes.is_empty(), "rien de partiel ne traîne : {restes:?}");
    }

    /// FENÊTRE SEULE (10/12/2026, `docs/chantiers/fenetre-ou-ecran.md`) : même avec KWin qui répond (le faux,
    /// `MONTEUR2_PLACE`) et deux écrans branchés, un seul enregistreur, par le portail, avec le jeton de VerdierCAM :
    /// ce qui est posé par-dessus sa fenêtre n'est pas filmé. Aucun relevé de place : l'image est la fenêtre.
    #[test]
    #[cfg(target_os = "linux")]
    fn la_fenetre_seule_passe_par_le_portail() {
        let _un_seul = ENREGISTREUR.lock().unwrap_or_else(|e| e.into_inner());
        let dossier = std::env::temp_dir().join(format!("monteur-fenetre-seule-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dossier);
        std::fs::create_dir_all(&dossier).unwrap();
        let faux = faux_enregistreur(&dossier, &["DP-1", "DP-2"]);
        let kwin = faux_kwin(&dossier);
        // SAFETY : les contrôles de ce module qui posent MONTEUR2_ECRAN et MONTEUR2_PLACE passent un à la fois
        // (ENREGISTREUR).
        unsafe {
            std::env::set_var("MONTEUR2_ECRAN", &faux);
            std::env::set_var("MONTEUR2_PLACE", &kwin);
        }
        assert_eq!(ecrans_branches(), ["DP-1", "DP-2"], "le faux enregistreur liste deux écrans");
        let jeton = dossier.join("portail-verdiercam");
        let (mut c, filme) = filmer_verdiercam(&dossier, Cadrage::FenetreSeule, &jeton, &[7], Some(7), false).unwrap();
        let fin = filmer_puis_arreter(&mut c, 1.2);
        unsafe { std::env::remove_var("MONTEUR2_PLACE") };
        let arguments = std::fs::read_to_string(dossier.join("arguments")).unwrap_or_default();
        let prise = match fin {
            Some(Fin::Prise(p, _)) => p,
            Some(Fin::Erreur(e)) => panic!("{e}"),
            _ => panic!("pas de prise"),
        };
        let place = noyau::ecrans::chemin_place(&prise).exists();
        let (releves, ecrans, restes) = (noms_avec(&dossier, "place"), noms_avec(&dossier, "écrans"), noms_avec(&dossier, "partiel"));
        let _ = std::fs::remove_dir_all(&dossier);
        assert_eq!(filme, Filme::Fenetre { monteur_oublie: false, choix: None });
        assert_eq!(arguments.lines().count(), 1, "un seul enregistreur, deux écrans ou pas : {arguments}");
        assert!(arguments.starts_with("-w portal "), "la fenêtre par le portail : {arguments}");
        assert!(arguments.contains(&format!("-restore-portal-session yes -portal-session-token-filepath {}", jeton.display())), "le jeton de VerdierCAM : {arguments}");
        assert!(!place && releves.is_empty(), "aucun relevé de place : {releves:?}");
        assert!(ecrans.is_empty(), "pas d'écrans à coller : {ecrans:?}");
        assert!(restes.is_empty(), "rien de partiel ne traîne : {restes:?}");
    }

    /// LA BOÎTE DE KDE QUI NE VIENT PAS, EN FENÊTRE SEULE (10/12/2026) : un faux enregistreur qui attend le choix de la
    /// fenêtre sans jamais avoir de première image. Par le portail (Filmer VerdierCAM en fenêtre seule), la veille se
    /// déclenche une fois passé le seuil, et une seule fois ; l'écran filmé par son nom, qui n'a pas de boîte, jamais.
    #[test]
    #[cfg(target_os = "linux")]
    fn la_boite_de_kde_qui_ne_vient_pas_se_dit_en_fenetre_seule() {
        let _un_seul = ENREGISTREUR.lock().unwrap_or_else(|e| e.into_inner());
        let dossier = std::env::temp_dir().join(format!("monteur-boite-kde-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dossier);
        std::fs::create_dir_all(&dossier).unwrap();
        let faux = dossier.join("sans-boite.sh");
        std::fs::write(
            &faux,
            "#!/bin/sh\nif [ \"$1\" = \"--list-capture-options\" ]; then printf 'DP-1|1920x1080\\n'; exit 0; fi\nfin=0\ntrap 'fin=1' INT\nwhile [ $fin = 0 ]; do sleep 0.05; done\nexit 1\n",
        )
        .unwrap();
        Command::new("chmod").arg("+x").arg(&faux).status().unwrap();
        // SAFETY : les contrôles de ce module qui posent MONTEUR2_ECRAN passent un à la fois (ENREGISTREUR).
        unsafe { std::env::set_var("MONTEUR2_ECRAN", &faux) };
        let jeton = dossier.join("portail-verdiercam");
        let (mut portail, filme) = filmer_verdiercam(&dossier, Cadrage::FenetreSeule, &jeton, &[7], Some(7), false).unwrap();
        let mut ecran = Capture::lancer_ecrans(&dossier, &["DP-1".into()], false).unwrap();
        let tout_de_suite = (portail.boite_kde_en_retard(0.4), ecran.boite_kde_en_retard(0.4));
        std::thread::sleep(Duration::from_millis(600));
        let apres = (portail.boite_kde_en_retard(0.4), ecran.boite_kde_en_retard(0.4));
        let encore = portail.boite_kde_en_retard(0.4);
        for c in [&mut portail, &mut ecran] {
            c.arreter();
            let limite = Instant::now() + Duration::from_secs(15);
            while c.suivre().is_none() && Instant::now() < limite {
                std::thread::sleep(Duration::from_millis(50));
            }
        }
        let _ = std::fs::remove_dir_all(&dossier);
        assert_eq!(filme, Filme::Fenetre { monteur_oublie: false, choix: None });
        assert_eq!(tout_de_suite, (false, false), "avant le seuil, rien");
        assert_eq!(apres, (true, false), "le seuil passé : dit par le portail, jamais pour un écran filmé par son nom");
        assert!(!encore, "une seule fois par prise");
    }

    /// Ce que KDE gardait pour le jeton de VerdierCAM chez Christophe le 10/12/2026 (la fin de la réponse du magasin des
    /// permissions) : une fenêtre de l'application `fr.atelierduverdier.Monteur2`, « Monteur VerdierCAM », en UTF-16.
    fn donnees_kde(application: &str, titre: &str) -> Vec<u8> {
        let utf16 = |t: &str| -> Vec<u8> { t.encode_utf16().flat_map(u16::to_be_bytes).collect() };
        let mut d = b"\x00\x00\x00\x19QList<WindowRestoreInfo>\x00\x00\x00\x00\x01".to_vec();
        d.extend((application.len() as u32 * 2).to_be_bytes());
        d.extend(utf16(application));
        d.extend((titre.encode_utf16().count() as u32 * 2).to_be_bytes());
        d.extend(utf16(titre));
        // Le magasin nomme aussi, en UTF-8, l'application qui a demandé le jeton : le Monteur, toujours.
        d.extend(b"fr.atelierduverdier.Monteur2");
        d
    }

    /// LE JETON QUI FILME LE MONTEUR (10/12/2026, Christophe : « ça m'a enregistré en fait la fenêtre du Monteur ») :
    /// reconnu dans ce que KDE garde, par l'application de la fenêtre en UTF-16, pas par celle, en UTF-8, qui a demandé
    /// le jeton.
    #[test]
    fn le_jeton_qui_vise_le_monteur_se_reconnait() {
        assert!(donnees_kde_visent_le_monteur(&donnees_kde("fr.atelierduverdier.Monteur2", "Monteur VerdierCAM")));
        assert!(!donnees_kde_visent_le_monteur(&donnees_kde("VerdierCAM", "VerdierCAM — gnome.vcam")));
        assert!(!donnees_kde_visent_le_monteur(b""));
    }

    /// En fenêtre seule, un jeton gardé qui reprend la fenêtre du Monteur est oublié avant de filmer (la boîte de KDE se
    /// rouvre, le message le dit) ; celui de VerdierCAM est gardé. Faux KDE : `MONTEUR2_JETON_KDE`.
    #[test]
    #[cfg(target_os = "linux")]
    fn le_jeton_qui_filme_le_monteur_est_oublie() {
        let _un_seul = ENREGISTREUR.lock().unwrap_or_else(|e| e.into_inner());
        let dossier = std::env::temp_dir().join(format!("monteur-jeton-monteur-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dossier);
        std::fs::create_dir_all(&dossier).unwrap();
        let faux = faux_enregistreur(&dossier, &["DP-1"]);
        let (kde_monteur, kde_verdiercam) = (dossier.join("kde-monteur"), dossier.join("kde-verdiercam"));
        std::fs::write(&kde_monteur, donnees_kde("fr.atelierduverdier.Monteur2", "Monteur VerdierCAM")).unwrap();
        std::fs::write(&kde_verdiercam, donnees_kde("VerdierCAM", "VerdierCAM")).unwrap();
        let jeton = dossier.join("portail-verdiercam");
        // SAFETY : les contrôles de ce module qui posent MONTEUR2_ECRAN et MONTEUR2_JETON_KDE passent un à la fois
        // (ENREGISTREUR).
        unsafe {
            std::env::set_var("MONTEUR2_ECRAN", &faux);
            std::env::set_var("MONTEUR2_JETON_KDE", &kde_verdiercam);
        }
        std::fs::write(&jeton, "HaaXgUhvHnC_HrySPQoMHA").unwrap();
        let garde = (oublier_un_jeton_du_monteur(&jeton), jeton.exists());
        unsafe { std::env::set_var("MONTEUR2_JETON_KDE", &kde_monteur) };
        let (mut c, filme) = filmer_verdiercam(&dossier, Cadrage::FenetreSeule, &jeton, &[7], Some(7), false).unwrap();
        let oublie = !jeton.exists();
        let fin = filmer_puis_arreter(&mut c, 0.2);
        unsafe { std::env::remove_var("MONTEUR2_JETON_KDE") };
        let arguments = std::fs::read_to_string(dossier.join("arguments")).unwrap_or_default();
        let _ = std::fs::remove_dir_all(&dossier);
        assert_eq!(garde, (false, true), "le jeton de VerdierCAM est gardé");
        assert_eq!(filme, Filme::Fenetre { monteur_oublie: true, choix: None });
        assert!(oublie, "le jeton du Monteur est oublié avant de filmer");
        assert!(arguments.contains("-restore-portal-session yes"), "la boîte de KDE redemandera, puis gardera le bon : {arguments}");
        assert!(matches!(fin, Some(Fin::Prise(..))), "la prise se fait quand même");
    }

    /// À LA MAIN, sur le vrai bureau, en lecture seule : ce que KDE garde pour le jeton de VerdierCAM du Monteur de ce
    /// poste vise-t-il le Monteur ? `cargo test -p appli -- --ignored essai_jeton_kde_sur_le_vrai_bureau --nocapture`
    #[test]
    #[ignore]
    #[cfg(target_os = "linux")]
    fn essai_jeton_kde_sur_le_vrai_bureau() {
        let chemin = noyau::systeme::donnees().join("portail-verdiercam");
        let jeton = std::fs::read_to_string(&chemin).expect("pas de jeton de VerdierCAM sur ce poste");
        let donnees = donnees_kde_du_jeton(jeton.trim()).expect("KDE ne répond pas");
        println!("{} octets ; vise le Monteur : {}", donnees.len(), donnees_kde_visent_le_monteur(&donnees));
    }

    /// PLUSIEURS VERDIERCAM (10/12/2026, Christophe : « j'ai pris la mauvaise ») : en fenêtre seule, le jeton gardé
    /// est oublié pour que la boîte de KDE se rouvre, la prise part par le portail, et le titre de la fenêtre du
    /// VerdierCAM suivi est rendu (le faux KWin en liste trois). Un seul VerdierCAM : le jeton est gardé, rien à dire.
    #[test]
    #[cfg(target_os = "linux")]
    fn plusieurs_verdiercam_la_boite_se_rouvre_et_dit_laquelle() {
        let _un_seul = ENREGISTREUR.lock().unwrap_or_else(|e| e.into_inner());
        let dossier = std::env::temp_dir().join(format!("monteur-plusieurs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dossier);
        std::fs::create_dir_all(&dossier).unwrap();
        let faux = faux_enregistreur(&dossier, &["DP-1"]);
        let kwin = dossier.join("kwin.json");
        std::fs::write(&kwin, r#"{"souris":[10,10],"verdiercams":[[2198821,"VerdierCAM"],[2531505,"cuisine.vcam — VerdierCAM"],[2274165,"VerdierCAM"]]}"#).unwrap();
        let kde = dossier.join("kde");
        std::fs::write(&kde, donnees_kde("verdiercam", "VerdierCAM")).unwrap();
        // SAFETY : les contrôles de ce module qui posent ces variables passent un à la fois (ENREGISTREUR).
        unsafe {
            std::env::set_var("MONTEUR2_ECRAN", &faux);
            std::env::set_var("MONTEUR2_PLACE", &kwin);
            std::env::set_var("MONTEUR2_JETON_KDE", &kde);
        }
        let jeton = dossier.join("portail-verdiercam");
        let ouverts = [2198821, 2274165, 2531505];
        std::fs::write(&jeton, "jeton-de-16h11\n").unwrap();
        let mut plusieurs = filmer_verdiercam(&dossier, Cadrage::FenetreSeule, &jeton, &ouverts, Some(2531505), false);
        let jeton_oublie = !jeton.exists();
        let arguments = std::fs::read_to_string(dossier.join("arguments")).unwrap_or_default();
        if let Ok((c, _)) = &mut plusieurs {
            let _ = filmer_puis_arreter(c, 0.2);
        }
        std::fs::write(&jeton, "jeton-de-16h34\n").unwrap();
        let mut un = filmer_verdiercam(&dossier, Cadrage::FenetreSeule, &jeton, &[2531505], Some(2531505), false);
        let jeton_garde = jeton.exists();
        if let Ok((c, _)) = &mut un {
            let _ = filmer_puis_arreter(c, 0.2);
        }
        // L'écran entier qui retombe sur le portail (KWin muet) : trois VerdierCAM, mais rien à choisir, le jeton reste.
        unsafe { std::env::set_var("MONTEUR2_PLACE", dossier.join("kwin-muet.json")) };
        let mut repli = filmer_verdiercam(&dossier, Cadrage::EcranEntier, &jeton, &ouverts, Some(2531505), false);
        let jeton_garde_en_ecran = jeton.exists();
        if let Ok((c, _)) = &mut repli {
            let _ = filmer_puis_arreter(c, 0.2);
        }
        unsafe {
            std::env::remove_var("MONTEUR2_PLACE");
            std::env::remove_var("MONTEUR2_JETON_KDE");
        }
        let _ = std::fs::remove_dir_all(&dossier);
        let attendu = Choix { nombre: 3, titre: Some("cuisine.vcam — VerdierCAM".into()), meme_titre: false };
        assert_eq!(plusieurs.map(|(_, f)| f), Ok(Filme::Fenetre { monteur_oublie: false, choix: Some(attendu) }));
        assert!(jeton_oublie, "trois VerdierCAM : le jeton est oublié, la boîte de KDE se rouvre");
        assert!(arguments.starts_with("-w portal "), "par le portail : {arguments}");
        assert_eq!(un.map(|(_, f)| f), Ok(Filme::Fenetre { monteur_oublie: false, choix: None }));
        assert!(jeton_garde, "un seul VerdierCAM : le jeton est gardé");
        assert_eq!(repli.map(|(_, f)| f), Ok(Filme::Fenetre { monteur_oublie: false, choix: None }), "écran entier retombé sur le portail : rien à choisir");
        assert!(jeton_garde_en_ecran, "écran entier retombé sur le portail : le jeton reste");
    }

    /// Laquelle choisir : le titre du VerdierCAM suivi ; partagé avec un autre, la boîte ne les distingue pas ; suivi
    /// inconnu ou absent de KWin, pas de titre.
    #[test]
    fn le_choix_parmi_plusieurs_verdiercam() {
        let f = |l: &[(u32, &str)]| l.iter().map(|(p, t)| (*p, t.to_string())).collect::<Vec<_>>();
        let trois = f(&[(1, "VerdierCAM"), (2, "porte.vcam — VerdierCAM"), (3, "VerdierCAM")]);
        assert_eq!(choix_parmi(&trois, 3, Some(2)), Choix { nombre: 3, titre: Some("porte.vcam — VerdierCAM".into()), meme_titre: false });
        assert_eq!(choix_parmi(&trois, 3, Some(3)), Choix { nombre: 3, titre: Some("VerdierCAM".into()), meme_titre: true });
        assert_eq!(choix_parmi(&trois, 3, None), Choix { nombre: 3, titre: None, meme_titre: false });
        assert_eq!(choix_parmi(&[], 2, Some(2)), Choix { nombre: 2, titre: None, meme_titre: false });
    }

    /// Ce qu'un regard conclut : il faut quatre images clés ; un seul point changé, c'est que ça bouge ; immobile, c'est
    /// figé seulement si les gestes arrivent.
    #[test]
    fn un_regard_sur_l_image() {
        assert_eq!(regarder(&[0, 0], true), Regard::Attendre, "trop tôt");
        assert_eq!(regarder(&[0, 0, 1], true), Regard::Bouge);
        assert_eq!(regarder(&[0, 0, 0], true), Regard::Figee);
        assert_eq!(regarder(&[0, 0, 0, 0], false), Regard::Attendre, "on parle sans toucher à VerdierCAM : rien à dire");
        // Deux images grises : un bruit de quelques niveaux ne compte pas, un point bien changé si.
        let taille = REGARD_L * REGARD_H;
        let mut octets = vec![100u8; taille * 3];
        octets[taille + 5] = 104;
        octets[2 * taille + 7] = 180;
        assert_eq!(changements(&octets), [0, 1]);
    }

    /// Un faux enregistreur qui écrit vraiment sa vidéo pendant la prise, en MP4 par fragments comme le vrai : `source`
    /// est une entrée lavfi (une couleur : figée ; une mire : vivante).
    /// ffmpeg prend la place du script (`exec`) : le SIGINT de l'arrêt lui arrive à lui, même une fraction de seconde
    /// après le départ. Lancé en arrière-plan derrière un `trap`, il survivait à un arrêt trop rapide (le 10/12/2026 :
    /// un ffmpeg orphelin sur une source sans fin, qui gardait le verrou des constructions). `-t 60` : jamais plus.
    fn faux_enregistreur_vivant(dossier: &Path, source: &str) -> PathBuf {
        let faux = dossier.join(format!("vivant-{}.sh", source.split(['=', ':']).next().unwrap_or("x")));
        std::fs::write(
            &faux,
            format!(
                r#"#!/bin/sh
o=""
while [ $# -gt 0 ]; do case "$1" in -o) o="$2"; shift;; esac; shift; done
printf 'x\nx %s\n' "$(date +%s%6N)" > "$o.ts"
exec ffmpeg -v error -nostdin -re -f lavfi -i "{source}" -t 60 -c:v libx264 -g 15 -movflags +hybrid_fragmented -flush_packets 1 -y "$o"
"#
            ),
        )
        .unwrap();
        Command::new("chmod").arg("+x").arg(&faux).status().unwrap();
        faux
    }

    /// Un faux enregistreur d'écrans, qui écrit sa vidéo par fragments pendant la prise : DP-1 figé (une couleur), DP-2
    /// une mire qui bouge, ou figé lui aussi.
    fn faux_enregistreur_deux_ecrans(dossier: &Path, dp2_bouge: bool) -> PathBuf {
        let dp2 = if dp2_bouge { "testsrc2=s=320x200:r=30" } else { "color=c=blue:s=320x200:r=30" };
        let faux = dossier.join(format!("deux-ecrans-{dp2_bouge}.sh"));
        std::fs::write(
            &faux,
            format!(
                r#"#!/bin/sh
o=""; w=""
while [ $# -gt 0 ]; do case "$1" in -o) o="$2"; shift;; -w) w="$2"; shift;; esac; shift; done
case "$w" in DP-2) s="{dp2}";; *) s="color=c=gray:s=320x200:r=30";; esac
printf 'x\nx %s\n' "$(date +%s%6N)" > "$o.ts"
exec ffmpeg -v error -nostdin -re -f lavfi -i "$s" -t 60 -c:v libx264 -g 15 -movflags +hybrid_fragmented -flush_packets 1 -y "$o"
"#
            ),
        )
        .unwrap();
        Command::new("chmod").arg("+x").arg(&faux).status().unwrap();
        faux
    }

    /// Une prise de `faux`, veillée, pendant que le journal de gestes grandit ou non : l'image figée a-t-elle été dite ?
    fn figee_dite(dossier: &Path, faux: &Path, gestes_qui_arrivent: bool) -> bool {
        figee_dite_par(dossier, faux, gestes_qui_arrivent, |d| Capture::lancer(d, None, false))
    }

    /// Pareil, la prise lancée par `lancer` (le portail, ou des écrans par leur nom).
    fn figee_dite_par(dossier: &Path, faux: &Path, gestes_qui_arrivent: bool, lancer: impl FnOnce(&Path) -> Result<Capture, String>) -> bool {
        let gestes = dossier.join("gestes");
        let _ = std::fs::remove_dir_all(&gestes);
        std::fs::create_dir_all(&gestes).unwrap();
        let journal = gestes.join("gestes 2026-12-10 16-34-27 pid2531505.jsonl");
        std::fs::write(&journal, "{\"type\":\"entete\",\"debut_ms\":0}\n").unwrap();
        // SAFETY : les contrôles de ce module qui posent MONTEUR2_ECRAN passent un à la fois (ENREGISTREUR).
        unsafe { std::env::set_var("MONTEUR2_ECRAN", faux) };
        let mut c = lancer(dossier).unwrap();
        c.veiller_l_image_avec(gestes, Duration::from_secs(3), Duration::from_secs(1), Duration::from_secs(12));
        let limite = Instant::now() + Duration::from_secs(15);
        let mut dite = false;
        let mut n = 0;
        while !dite && Instant::now() < limite {
            assert!(c.suivre().is_none());
            if gestes_qui_arrivent && c.temps().is_some() {
                n += 1;
                let mut f = std::fs::OpenOptions::new().append(true).open(&journal).unwrap();
                std::io::Write::write_all(&mut f, format!("{{\"t\":{n},\"type\":\"clic\",\"x\":10,\"y\":10}}\n").as_bytes()).unwrap();
            }
            dite = c.image_figee();
            std::thread::sleep(Duration::from_millis(100));
        }
        c.arreter();
        let limite = Instant::now() + Duration::from_secs(20);
        while c.suivre().is_none() && Instant::now() < limite {
            std::thread::sleep(Duration::from_millis(50));
        }
        dite
    }

    /// DEUX ÉCRANS EN ÉCRAN ENTIER (relecture de l'orchestrateur, 10/12/2026) : VerdierCAM sur DP-2 qui bouge, un
    /// document immobile sur DP-1, les gestes arrivent : rien à dire. Les deux figés : à dire.
    #[test]
    #[cfg(target_os = "linux")]
    fn deux_ecrans_un_qui_bouge_rien_a_dire() {
        let _un_seul = ENREGISTREUR.lock().unwrap_or_else(|e| e.into_inner());
        let dossier = std::env::temp_dir().join(format!("monteur-figee-ecrans-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dossier);
        std::fs::create_dir_all(&dossier).unwrap();
        let ecrans = ["DP-1".to_string(), "DP-2".to_string()];
        let lancer = |d: &Path| Capture::lancer_ecrans(d, &ecrans, false);
        let un_vivant = faux_enregistreur_deux_ecrans(&dossier, true);
        let tous_figes = faux_enregistreur_deux_ecrans(&dossier, false);
        let (a, b) = (figee_dite_par(&dossier, &un_vivant, true, lancer), figee_dite_par(&dossier, &tous_figes, true, lancer));
        let _ = std::fs::remove_dir_all(&dossier);
        assert!(!a, "DP-2 bouge : la prise est vivante");
        assert!(b, "les deux écrans figés : à dire");
    }

    /// LE FIL DU REGARD PARTI SANS RÉPONDRE (relecture de l'orchestrateur, 10/12/2026) : la veille n'attend pas pour
    /// toujours ; le regard est rendu, un prochain est prévu.
    #[test]
    #[cfg(target_os = "linux")]
    fn le_regard_perdu_ne_bloque_pas_la_veille() {
        let _un_seul = ENREGISTREUR.lock().unwrap_or_else(|e| e.into_inner());
        let dossier = std::env::temp_dir().join(format!("monteur-regard-perdu-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dossier);
        std::fs::create_dir_all(dossier.join("gestes")).unwrap();
        let faux = faux_enregistreur_vivant(&dossier, "color=c=gray:s=320x200:r=30");
        // SAFETY : les contrôles de ce module qui posent MONTEUR2_ECRAN passent un à la fois (ENREGISTREUR).
        unsafe { std::env::set_var("MONTEUR2_ECRAN", &faux) };
        let mut c = Capture::lancer(&dossier, None, false).unwrap();
        c.veiller_l_image_avec(dossier.join("gestes"), Duration::from_secs(60), Duration::from_secs(5), Duration::from_secs(90));
        let limite = Instant::now() + Duration::from_secs(10);
        while c.temps().is_none() && Instant::now() < limite {
            assert!(c.suivre().is_none());
            std::thread::sleep(Duration::from_millis(50));
        }
        let (envoi, recu) = mpsc::channel::<Vec<Vec<usize>>>();
        drop(envoi);
        c.veille.as_mut().unwrap().regard = Some(recu);
        let _ = c.suivre();
        let v = c.veille.as_ref().unwrap();
        let (libre, encore, prevu) = (v.regard.is_none(), !v.finie, v.prochain.is_some_and(|p| p > Instant::now()));
        c.arreter();
        let limite = Instant::now() + Duration::from_secs(20);
        while c.suivre().is_none() && Instant::now() < limite {
            std::thread::sleep(Duration::from_millis(50));
        }
        let _ = std::fs::remove_dir_all(&dossier);
        assert!(libre && encore && prevu, "regard rendu : {libre}, veille encore là : {encore}, prochain prévu : {prevu}");
    }

    /// Un regard sur plusieurs écrans : un qui bouge suffit ; figé seulement si tous le sont ; rien vu, on attend.
    #[test]
    fn un_regard_sur_plusieurs_ecrans() {
        assert_eq!(regarder_les_ecrans(&[vec![0, 0, 0], vec![0, 5, 0]], true), Regard::Bouge);
        assert_eq!(regarder_les_ecrans(&[vec![0, 0, 0], vec![0, 0, 0]], true), Regard::Figee);
        assert_eq!(regarder_les_ecrans(&[vec![0, 0, 0], vec![0]], true), Regard::Attendre, "l'autre pas encore lisible");
        assert_eq!(regarder_les_ecrans(&[], true), Regard::Attendre, "le fil du regard parti : un regard vide");
    }

    /// L'IMAGE FIGÉE DITE PENDANT LA PRISE (10/12/2026, deuxième essai de Christophe : deux prises figées, rien ne l'a
    /// dit). Un faux enregistreur écrit sa vidéo pendant la prise, comme le vrai : figée (une couleur) pendant que les
    /// gestes arrivent, la veille le dit ; une mire qui bouge, non ; figée sans geste (on parle), non plus.
    #[test]
    fn l_image_figee_se_dit_pendant_la_prise() {
        let _un_seul = ENREGISTREUR.lock().unwrap_or_else(|e| e.into_inner());
        let dossier = std::env::temp_dir().join(format!("monteur-figee-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dossier);
        std::fs::create_dir_all(&dossier).unwrap();
        let figee = faux_enregistreur_vivant(&dossier, "color=c=gray:s=320x200:r=30");
        let vivante = faux_enregistreur_vivant(&dossier, "testsrc2=s=320x200:r=30");
        let (a, b, c) = (figee_dite(&dossier, &figee, true), figee_dite(&dossier, &vivante, true), figee_dite(&dossier, &figee, false));
        let _ = std::fs::remove_dir_all(&dossier);
        assert!(a, "figée pendant que les gestes arrivent : à dire");
        assert!(!b, "une image qui bouge : rien à dire");
        assert!(!c, "figée sans geste : rien à dire");
    }

    /// Le choix est gardé d'une prise à l'autre ; la première fois, l'écran entier (rien ne change pour Christophe tant
    /// qu'il n'y touche pas).
    #[test]
    fn le_cadrage_est_garde() {
        let dossier = std::env::temp_dir().join(format!("monteur-cadrage-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dossier);
        let chemin = dossier.join("monteur").join("fenetre-seule");
        assert_eq!(cadrage_garde(&chemin), Cadrage::EcranEntier, "la première fois");
        garder_cadrage(&chemin, Cadrage::FenetreSeule).unwrap();
        assert_eq!(cadrage_garde(&chemin), Cadrage::FenetreSeule);
        garder_cadrage(&chemin, Cadrage::FenetreSeule).unwrap();
        assert_eq!(cadrage_garde(&chemin), Cadrage::FenetreSeule, "choisi deux fois");
        garder_cadrage(&chemin, Cadrage::EcranEntier).unwrap();
        assert_eq!(cadrage_garde(&chemin), Cadrage::EcranEntier);
        garder_cadrage(&chemin, Cadrage::EcranEntier).unwrap();
        assert_eq!(cadrage_garde(&chemin), Cadrage::EcranEntier, "choisi deux fois");
        let _ = std::fs::remove_dir_all(&dossier);
    }

    /// DEUX ÉCRANS (07/12/2026) : un faux enregistreur par écran, qui note sa première image puis, à SIGINT, écrit une
    /// vidéo de 6 s, rouge avec deux pistes de son pour le premier, bleue et muette pour l'autre. La prise doit finir en
    /// une vidéo avec le son, les deux écrans bruts rangés dans `écrans/`.
    #[test]
    fn deux_ecrans_font_une_prise() {
        let _un_seul = ENREGISTREUR.lock().unwrap_or_else(|e| e.into_inner());
        let dossier = std::env::temp_dir().join(format!("monteur-deux-ecrans-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dossier);
        std::fs::create_dir_all(&dossier).unwrap();
        let faux = dossier.join("faux.sh");
        std::fs::write(
            &faux,
            r#"#!/bin/sh
o=""; w=""; son=0
while [ $# -gt 0 ]; do case "$1" in -o) o="$2"; shift;; -w) w="$2"; shift;; -a) son=1;; esac; shift; done
fin=0
trap 'fin=1' INT
trap '' USR2
printf 'x\nx %s\n' "$(date +%s%6N)" > "$o.ts"
while [ $fin = 0 ]; do sleep 0.05; done
if [ $son = 1 ]; then
  ffmpeg -v error -y -f lavfi -i color=c=red:s=160x100:r=30:d=6 -f lavfi -i sine=d=6 -f lavfi -i sine=f=880:d=6 -map 0 -map 1 -map 2 -c:v libx264 -c:a aac "$o"
else
  ffmpeg -v error -y -f lavfi -i color=c=blue:s=160x90:r=30:d=6 -c:v libx264 "$o"
fi
"#,
        )
        .unwrap();
        Command::new("chmod").arg("+x").arg(&faux).status().unwrap();
        // SAFETY : les contrôles de ce module qui posent MONTEUR2_ECRAN passent un à la fois (ENREGISTREUR).
        unsafe { std::env::set_var("MONTEUR2_ECRAN", &faux) };
        let mut c = Capture::lancer_ecrans(&dossier, &["DP-1".into(), "DP-2".into()], false).unwrap();
        let limite = Instant::now() + Duration::from_secs(10);
        while c.temps().is_none() && Instant::now() < limite {
            assert!(c.suivre().is_none());
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(c.temps().is_some(), "les deux premières images n'arrivent pas");
        c.arreter();
        let limite = Instant::now() + Duration::from_secs(60);
        let mut fin = None;
        while fin.is_none() && Instant::now() < limite {
            fin = c.suivre();
            std::thread::sleep(Duration::from_millis(50));
        }
        let ecrans: Vec<String> = std::fs::read_dir(dossier.join("écrans"))
            .map(|d| d.filter_map(Result::ok).map(|e| e.file_name().to_string_lossy().into_owned()).collect())
            .unwrap_or_default();
        let prise = match fin {
            Some(Fin::Prise(p, _)) => p,
            Some(Fin::Erreur(e)) => panic!("{e}"),
            _ => panic!("pas de prise"),
        };
        let infos = sonder(&prise).unwrap();
        let _ = std::fs::remove_dir_all(&dossier);
        assert_eq!(ecrans.len(), 2, "{ecrans:?}");
        assert!(ecrans.iter().any(|n| n.ends_with(" DP-1.mp4")) && ecrans.iter().any(|n| n.ends_with(" DP-2.mp4")), "{ecrans:?}");
        assert_eq!((infos.largeur, infos.hauteur), (160, 100), "la taille du plus grand écran");
        assert!(infos.son, "le son de la prise");
        assert!((infos.duree - 6.0).abs() < 0.5, "{} s", infos.duree);
    }
}

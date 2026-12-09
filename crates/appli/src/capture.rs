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

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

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
pub fn ecrans_branches() -> Vec<String> {
    let Ok(s) = noyau::systeme::commande(enregistreur()).arg("--list-capture-options").stdin(Stdio::null()).stderr(Stdio::null()).output() else {
        return Vec::new();
    };
    String::from_utf8_lossy(&s.stdout)
        .lines()
        .filter_map(|l| l.split_once('|'))
        .map(|(nom, _)| nom.trim().to_string())
        .filter(|nom| !nom.is_empty())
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

/// L'enregistreur pour la fenêtre de VerdierCAM à sa place (idée 2) : sa zone, ou l'écran entier en plein écran.
fn commande_place(place: &noyau::ecrans::PlaceFenetre) -> Command {
    let (cible, zone) = noyau::ecrans::cible_enregistreur(place);
    let mut commande = commande_enregistreur(&cible, true);
    if let Some(z) = zone {
        commande.args(["-region", &z]);
    }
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

    /// UN SEUL ÉCRAN, SANS LA BOÎTE (07/12/2026, `docs/quinze-idees.md`, idée 2) : la fenêtre de VerdierCAM filmée à sa
    /// place, donnée par KWin (`place_kwin.rs`) ; l'écran entier si elle est en plein écran. Une seule vidéo, comme le
    /// portail en donnait une : rien à coller à l'arrêt.
    pub fn lancer_place(dossier: &Path, place: &noyau::ecrans::PlaceFenetre, avec_decompte: bool) -> Result<Self, String> {
        Self::demarrer(dossier, commande_place(place), avec_decompte)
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
        Ok(Self { enfant, partiel, dossier: dossier.to_path_buf(), micro: media::sons::Micro::lancer(SEUIL_MUET), decompte: None, decale: 0.0, avec_decompte, debut: None, lancee: Instant::now(), duree: None, stoppee: false, arret: None, relances: 0, fini: false, derniere_ligne, travail: None, premier: None, autres: Vec::new() })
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
        let (premier, autres) = (self.premier.clone(), std::mem::take(&mut self.autres));
        let (envoi, recu) = mpsc::channel();
        let fil = std::thread::spawn(move || {
            let _ = envoi.send(conclure(&partiel, &dossier, stoppee, reussi, decale, &ligne, premier, autres));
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
fn coller_les_ecrans(cible: &Path, instant: f64, decale: f64, premier: &str, autres: Vec<(String, PathBuf, Option<f64>)>) -> Result<(), String> {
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
    ecrans::assembler(&sources, journal.as_ref(), decalage, infos.duree, cible).map(|_| ()).map_err(remettre)
}

#[allow(clippy::too_many_arguments)]
fn conclure(partiel: &Path, dossier: &Path, stoppee: bool, reussi: bool, decale: f64, ligne: &str, premier: Option<String>, autres: Vec<Autre>) -> Fin {
    let autres = attendre_les_autres(autres);
    let ts = horodatage_du(partiel);
    // La pause du décompte n'est pas dans la vidéo : elle commence à la fin de cette pause.
    let premiere = std::fs::read_to_string(&ts).ok().and_then(|t| noyau::videos::lire_premiere_image(&t)).map(|t| t + decale);
    let _ = std::fs::remove_file(&ts);
    let Some(instant) = premiere else {
        let _ = std::fs::remove_file(partiel);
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
            if let Some(premier) = premier.filter(|_| !autres.is_empty())
                && let Err(e) = coller_les_ecrans(&cible, instant, decale, &premier, autres)
            {
                return Fin::Erreur(format!("Les écrans n'ont pas pu être collés ({e}) : la prise garde le premier, {}", cible.display()));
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
                conclure(&self.partiel, &self.dossier, self.stoppee, e.success(), self.decale, &ligne, self.premier.clone(), autres);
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

    /// UN SEUL ÉCRAN, SANS LA BOÎTE (idée 2) : la fenêtre filmée par sa zone, l'écran entier en plein écran.
    #[test]
    fn la_fenetre_se_filme_a_sa_place() {
        let args = |texte: &str| -> Vec<String> {
            let p = noyau::ecrans::lire_place(texte).unwrap();
            commande_place(&p).get_args().map(|a| a.to_string_lossy().into_owned()).collect()
        };
        let zone = args("10 40 1910 1130 0 DP-1 1");
        let i = zone.iter().position(|a| a == "-w").unwrap();
        assert_eq!(zone[i + 1], "region");
        let j = zone.iter().position(|a| a == "-region").unwrap();
        assert_eq!(zone[j + 1], "1910x1130+10+40");
        assert!(zone.iter().any(|a| a == "default_input"), "la voix avec");
        let plein = args("0 0 1920 1200 1 DP-1 1");
        let i = plein.iter().position(|a| a == "-w").unwrap();
        assert_eq!(plein[i + 1], "DP-1");
        assert!(!plein.iter().any(|a| a == "-region"));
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

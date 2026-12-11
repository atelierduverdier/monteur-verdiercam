//! Le Monteur 2 : la fenêtre. Prises à gauche, visionneuse au milieu, inspecteur à droite, ligne de
//! temps en bas (la maquette Design du 04/11/2026). Le montage s'écrit seul à côté de la vidéo,
//! au même format que le Monteur 1 ; la vidéo n'est jamais touchée.
//!
//! `monteur2 [dossier]` : sans dossier, celui des fiches du Monteur 1, sinon « Copies d'écran ».

// Sous Windows, pas de console noire derrière la fenêtre (les plantages vont dans
// monteur2-plantages.log) ; la version de mise au point la garde.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

// Filmer : gpu-screen-recorder sous Linux (capture.rs), la capture de Windows ailleurs (capture_windows.rs, qui
// s'appuie sur enregistreur.rs, commun et essayé sous Linux).
#[cfg_attr(windows, path = "capture_windows.rs")]
mod capture;
mod aide;
mod deja_ouvert;
#[cfg_attr(not(windows), allow(dead_code))]
mod enregistreur;
mod etat;
mod ligne;
mod midi;
mod miniatures;
mod notification;
mod outils;
#[cfg(target_os = "linux")]
mod place_kwin;
mod presse_papiers;
mod raccourci;
mod scenario;
mod telechargement;
mod vignette;
mod voix;
mod vue;
mod webcam;
mod youtube;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};

use composeur::police::Polices;
use dear_app::{
    AppConfig, Application, ApplicationStage, DockingConfig, EventContext, FrameContext, GpuContext, InitContext, InitializedContext,
    RedrawMode, RunError, WgpuConfig, WgpuPreset, run,
};
use dear_imgui_rs::*;
use noyau::fiches::Fiches;

use etat::{Choix, Dossier, Prise, Sorte, temps};

const INTER: &[u8] = include_bytes!("../../../ressources/polices/Inter-Regular.ttf");
const INTER_GRAS: &[u8] = include_bytes!("../../../ressources/polices/Inter-SemiBold.ttf");
const MONO: &[u8] = include_bytes!("../../../ressources/polices/JetBrainsMono-Medium.ttf");

struct Panneaux {
    prises: WindowKey,
    visionneuse: WindowKey,
    inspecteur: WindowKey,
    ligne: WindowKey,
    vignette: WindowKey,
    youtube: WindowKey,
    texte: WindowKey,
}

impl Panneaux {
    fn new() -> Self {
        let cle = |id, titre| WindowKey::new(id, titre).expect("clé de panneau");
        Self {
            prises: cle("prises", "Prises"),
            visionneuse: cle("visionneuse", "Visionneuse"),
            inspecteur: cle("inspecteur", "Inspecteur"),
            ligne: cle("ligne", "Ligne de temps"),
            vignette: cle("vignette", "Vignette"),
            youtube: cle("youtube", "YouTube"),
            texte: cle("texte", "Texte"),
        }
    }

    fn disposition(&self) -> DockLayout {
        DockLayout::split(
            DockSplit::Down,
            0.38,
            DockLayout::tabs([&self.ligne]),
            DockLayout::split(
                DockSplit::Left,
                0.17,
                DockLayout::tabs([&self.prises]),
                DockLayout::split(DockSplit::Right, 0.24, DockLayout::tabs([&self.texte, &self.inspecteur]), DockLayout::tabs([&self.visionneuse, &self.vignette, &self.youtube])),
            ),
        )
    }
}

/// Ce que la souris tient dans la visionneuse quand un zoom est choisi.
#[derive(Clone, Copy)]
enum Saisie {
    /// Le cadre entier : départ de la souris, centre de départ.
    Deplacer([f32; 2], f64, f64),
    /// Un coin, ou un cadre neuf qu'on trace : le point fixe, en fractions de l'image.
    Tracer(f64, f64),
}

/// Ce que la souris tient de la webcam dans la visionneuse : départ de la souris, et la place (x, y) ou la largeur
/// de départ.
#[derive(Clone, Copy)]
enum SaisieWebcam {
    Deplacer([f32; 2], f64, f64),
    Retailler([f32; 2], f64),
}

/// Les boutons de lecture, dessinés (Inter n'a pas ces signes en assez net).
#[derive(Clone, Copy)]
enum Forme {
    Lire,
    Pause,
    Stop,
    Debut,
    Fin,
    Reculer,
    Avancer,
}

/// Un bouton carré à icône ; rend vrai s'il est cliqué.
fn bouton_forme(ui: &Ui, id: &str, forme: Forme, primaire: bool, aide: &str) -> bool {
    let couleurs = primaire.then(|| {
        (
            ui.push_style_color(StyleColor::Button, charte::c(charte::ACCENT)),
            ui.push_style_color(StyleColor::ButtonHovered, charte::c(charte::ACCENT_HOVER)),
            ui.push_style_color(StyleColor::ButtonActive, charte::c(charte::ACCENT_PRESSED)),
        )
    });
    let clique = ui.button_with_size(format!("##{id}"), [if primaire { 46.0 } else { 34.0 }, 28.0]);
    if let Some((a, b, c)) = couleurs {
        c.pop();
        b.pop();
        a.pop();
    }
    if ui.is_item_hovered() {
        ui.tooltip_text(aide);
    }
    let (a, b) = (ui.item_rect_min(), ui.item_rect_max());
    let (cx, cy) = ((a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0);
    let encre = charte::c(if primaire { charte::ENCRE_SUR_ACCENT } else { charte::TEXT });
    let dl = ui.get_window_draw_list();
    let plein = |x0: f32, y0: f32, x1: f32, y1: f32| dl.add_rect([cx + x0, cy + y0], [cx + x1, cy + y1], encre).filled(true).build();
    let fleche = |x: f32, sens: f32| {
        dl.add_triangle([cx + x - 5.0 * sens, cy - 6.0], [cx + x - 5.0 * sens, cy + 6.0], [cx + x + 5.0 * sens, cy], encre).filled(true).build()
    };
    match forme {
        Forme::Lire => fleche(1.0, 1.0),
        Forme::Pause => {
            plein(-5.0, -6.0, -1.5, 6.0);
            plein(1.5, -6.0, 5.0, 6.0);
        }
        Forme::Stop => plein(-5.0, -5.0, 5.0, 5.0),
        Forme::Debut => {
            plein(-7.0, -6.0, -5.0, 6.0);
            fleche(0.0, -1.0);
        }
        Forme::Fin => {
            plein(5.0, -6.0, 7.0, 6.0);
            fleche(0.0, 1.0);
        }
        Forme::Reculer => {
            fleche(-4.0, -1.0);
            fleche(4.0, -1.0);
        }
        Forme::Avancer => {
            fleche(-4.0, 1.0);
            fleche(4.0, 1.0);
        }
    }
    clique
}

/// La hauteur du ruban, sous la barre de menus.
const RUBAN: f32 = 64.0;

/// Un rendu en fond : on continue de monter pendant ce temps.
/// Un rendu de la file : montage et voix figés au moment où il y entre.
enum EtatTravail {
    Attente,
    EnCours,
    /// `erreur` : la cause d'un échec, telle que le rendu l'a dite.
    Fini { secondes: f64, erreur: Option<String> },
}

struct Travail {
    nom: String,
    video: PathBuf,
    montage: noyau::montage::Montage,
    voix: noyau::voix::Voix,
    pre: usize,
    etat: EtatTravail,
    /// Un réel (idée 11) : son fichier à côté de la prise (` réel 1.mp4`) et son recadrage vertical. Il se rend seul,
    /// sans vignette ni carton.
    reel: Option<(String, String)>,
}

/// Les réels proposés pour une prise, recalculés quand son montage change ; les cases cochées restent.
struct Reels {
    video: PathBuf,
    version: u64,
    /// Le décalage du journal au moment où `souris` a été relue (point 3, relecture du 11/12/2026) : relire le
    /// journal entier est coûteux, et le montage change à chaque édition ; `souris` ne se recalcule que si la
    /// vidéo ou ce décalage change, jamais seulement parce que `version` a bougé.
    decalage_journal: f64,
    souris: Vec<(f64, f64, f64)>,
    extraits: Vec<(noyau::reels::Extrait, bool)>,
}

struct RenduEnCours {
    nom: String,
    suivi: Arc<rendu::Suivi>,
    fin: Receiver<Result<String, String>>,
    fil: std::thread::JoinHandle<()>,
    debut: std::time::Instant,
    /// Quand les images ont commencé : le temps restant se compte de là, la mesure du son mise à part.
    images: Option<std::time::Instant>,
}

struct Monteur {
    panneaux: Panneaux,
    dossier: Dossier,
    prise: Option<Prise>,
    vue: vue::Vue,
    ligne: ligne::Ligne,
    polices: Polices,
    message: String,
    gras: Option<FontId>,
    mono: Option<FontId>,
    /// Une prise à ouvrir au tour suivant (le clic arrive pendant le dessin de la liste).
    a_ouvrir: Option<PathBuf>,
    /// Le réglage d'un zoom à l'arrêt : ce que la souris tient dans la visionneuse.
    cadre_saisi: Option<Saisie>,
    webcam_saisie: Option<SaisieWebcam>,
    /// La webcam qui se filme avec la prise.
    webcam: Option<webcam::Webcam>,
    /// Les caméras du poste, cherchées une fois (sous Windows, ffmpeg les liste).
    cameras: Option<Vec<webcam::Camera>>,
    /// La caméra filmée avec chaque prise ; `None` : pas de webcam (`monteur/webcam`).
    camera_choisie: Option<String>,
    /// Les bascules de la webcam pendant la prise (Meta+F11, le nanoKONTROL2), à l'heure murale.
    webcam_bascules: Vec<f64>,
    miniatures: miniatures::Miniatures,
    fiches: Fiches,
    /// Une fiche changée, pas encore écrite.
    fiches_sales: bool,
    /// Un dossier à ouvrir au tour suivant.
    a_changer: Option<PathBuf>,
    /// Où sont les projets, et lesquels.
    racine: PathBuf,
    projets: Vec<PathBuf>,
    /// Le dossier de départ (les prises d'OBS).
    copies: PathBuf,
    /// Le dossier a changé : les miniatures sont à refaire.
    relire: bool,
    /// « Nouveau projet » : ouvrir la boîte au prochain tour, et le nom tapé.
    ouvrir_boite: bool,
    nom_projet: String,
    vignette: vignette::Vignette,
    bande: miniatures::Bande,
    bande_neuve: bool,
    rendu: Option<RenduEnCours>,
    file: Vec<Travail>,
    fenetre_rendre: bool,
    pre_choisi: usize,
    reels: Option<Reels>,
    /// Ce que sait la ligne à côté de Filmer (idée 3), et quand ce fut deviné ; la suivante, en cours.
    devine: Option<(std::time::Instant, Devine)>,
    devine_recu: Option<Receiver<Devine>>,
    /// Filmer VerdierCAM : sa fenêtre seule plutôt que son écran entier (Linux ; gardé dans `fenetre-seule`).
    fenetre_seule: bool,
    voix: voix::FenetreVoix,
    /// L'écran en train d'être filmé.
    capture: Option<capture::Capture>,
    /// Filmer VerdierCAM : l'enregistrement attend que sa fenêtre soit ouverte.
    capture_prevue: Option<std::time::Instant>,
    /// Le raccourci global, demandé au premier enregistrement.
    raccourci: Option<Receiver<raccourci::Evenement>>,
    /// Le nanoKONTROL2, écouté dès le lancement.
    midi: midi::Midi,
    /// Les prises dont on demande la mise à la corbeille, en attente de confirmation.
    a_jeter: Vec<PathBuf>,
    /// Les prises choisies dans la liste (Ctrl+clic, Maj+clic), pour les jeter d'un coup.
    selection: noyau::selection::Selection,
    ouvrir_corbeille: bool,
    /// Un enregistrement simple : il finit dans Copies d'écran, sans toucher au travail en cours.
    capture_simple: bool,
    /// Le modèle des sous-titres en train d'arriver, et la boîte qui le propose.
    telechargement: Option<telechargement::Telechargement>,
    ouvrir_modele: bool,
    /// Fermer pendant un téléchargement : la boîte qui le demande, puis la sortie confirmée.
    ouvrir_quitter: bool,
    quitter: bool,
    /// LA FILE S'ARRÊTE AVEC LE RENDU (11/12/2026) : « Arrêter le rendu », ou la fermeture pendant un
    /// rendu, ne doivent pas laisser repartir celui d'après tout seul ; « Reprendre la file » l'éteint.
    file_en_pause: bool,
    /// Fermer pendant un rendu (11/12/2026) : on n'attend jamais son fil depuis l'interface (ça gèlerait
    /// la fenêtre) ; l'arrêt est demandé, la fermeture attend qu'il se voie fini, sans bloquer.
    fermeture_apres_rendu: bool,
    /// Les boîtes de l'aide.
    ouvrir_ce_qu_il_faut: bool,
    ouvrir_a_propos: bool,
    /// Windows : la fenêtre à filmer, choisie dans la boîte du Monteur.
    #[cfg(windows)]
    choix_fenetre: Option<capture::ChoixFenetre>,
    /// Windows : quand VerdierCAM a été lancé pour être filmé ; sa fenêtre est attendue.
    #[cfg(windows)]
    verdiercam_lance: Option<std::time::Instant>,
    /// Windows : le VerdierCAM lancé par le Monteur, qui note ses gestes (Linux le lit dans `/proc`).
    #[cfg(windows)]
    verdiercam_pid: Option<u32>,
    /// La prise tout juste filmée : Préparer se lance dès qu'elle est ouverte.
    a_preparer: Option<PathBuf>,
    /// La prise que le rangement d'office n'a pas pu déplacer : elle se prépare où elle est, sans réessayer.
    sans_ranger: Option<PathBuf>,
    /// « Renommer le dossier ? » : le dossier du projet et le nom proposé, la boîte à ouvrir.
    nom_a_proposer: Option<(PathBuf, String)>,
    ouvrir_boite_nom: bool,
    /// Les dossiers à qui le nom a déjà été proposé depuis l'ouverture du Monteur.
    noms_proposes: Vec<PathBuf>,
    /// « Ranger cette vidéo dans son dossier » : le nom du projet et ce qui partirait où, la boîte à ouvrir.
    rangement_propose: Option<(String, Vec<(PathBuf, PathBuf)>)>,
    ouvrir_boite_ranger: bool,
    /// La demande de journal posée à un VerdierCAM déjà ouvert, pendant la prise (idée 1).
    demande_journal: Option<DemandeJournal>,
    /// Le panneau Texte : ce qu'on y cherche, et la phrase que la lecture y a amenée.
    cherche: String,
    phrase_suivie: Option<usize>,
    youtube: youtube::Youtube,
    /// Pour les essais : passer sur l'onglet YouTube.
    montrer_youtube: bool,
    montrer_texte: bool,
    montrer_vignette: bool,
    envoi: Option<youtube::Envoi>,
    /// Quand on a regardé le dossier pour la dernière fois.
    regarde: std::time::Instant,
    /// Une prise, un fichier projet ou VerdierCAM, choisis dans le dialogue de fichiers.
    prise_choisie: Option<Receiver<Option<PathBuf>>>,
    projet_choisi: Option<Receiver<Option<PathBuf>>>,
    /// « Enregistrer le projet » : le fichier choisi dans la boîte, en fond.
    projet_a_ecrire: Option<Receiver<Option<PathBuf>>>,
    verdiercam_choisi: Option<Receiver<Option<PathBuf>>>,
    /// Une vidéo qu'on importe, en fond : son chemin relatif, sa durée, par-dessus ?, l'instant.
    import: Option<Receiver<Result<Option<(String, f64, bool, f64)>, String>>>,
    /// Un déroulé d'essai (`MONTEUR2_SCENARIO`), sinon rien.
    scenario: Option<scenario::Scenario>,
}

fn dossier_de_depart(fiches: &Fiches) -> PathBuf {
    std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .or_else(|| fiches.dossier.clone())
        .unwrap_or_else(noyau::videos::dossier_defaut)
}

/// Ce que le dialogue de fichiers montre : un nom et des extensions (aucune : tout).
type Filtre = (&'static str, &'static [&'static str]);
const FILTRE_VIDEOS: Filtre = ("Vidéos", &["mp4", "mkv", "mov", "MP4", "MKV", "MOV"]);
const FILTRE_PROJETS: Filtre = ("Projets du Monteur", &["monteur"]);
const FILTRE_SONS: Filtre = ("Musiques", &["mp3", "ogg", "opus", "flac", "wav", "m4a", "aac", "MP3", "OGG", "FLAC", "WAV", "M4A"]);
/// La webcam filmée avec la prise `video` (instant 0 à l'heure `debut`) prend son nom, et le montage de la prise
/// l'incruste, calée. Rend ce que le message de fin en dit.
fn ranger_webcam(video: &Path, debut: f64, webcam: Result<(PathBuf, f64), String>, en_grand: &[noyau::montage::EnGrand]) -> String {
    let (partiel, debut_webcam) = match webcam {
        Ok(w) => w,
        Err(e) => return format!(" {e}"),
    };
    let cible = noyau::chemin_dans_le_projet(video, noyau::SUFFIXE_WEBCAM);
    if let Err(e) = std::fs::rename(&partiel, &cible) {
        return format!(" Webcam gardée sous {} : {e}", partiel.display());
    }
    let mut montage = noyau::montage::Montage::lire(&etat::chemin_montage(video)).unwrap_or_default();
    let chemin = etat::chemin_montage_a_ecrire(video);
    let nom = cible.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let mut w = noyau::montage::Webcam::nouvelle(nom, noyau::arrondi::arrondi(debut - debut_webcam, 3));
    w.en_grand = en_grand.to_vec();
    montage.webcam = Some(w);
    match montage.ecrire(&chemin) {
        Ok(()) => " Webcam filmée aussi.".into(),
        Err(e) => format!(" Webcam filmée, mais le montage ne s'écrit pas : {e}"),
    }
}

/// UN SEUL BOUTON FILMER, QUI DEVINE (07/12/2026, `docs/quinze-idees.md`, idée 3). La ligne à côté du bouton : ce
/// qu'un clic va faire. `ouvert` : VerdierCAM déjà ouvert, et s'il note déjà ses gestes ; `ecrans` : les écrans
/// branchés ; `trouve` : le Monteur sait où est VerdierCAM.
///
/// Sous Linux, depuis l'idée 16, c'est son écran entier qui est filmé (le navigateur passé devant se voit), ou sa
/// fenêtre seule si on l'a choisi à côté du bouton (10/12/2026, `docs/chantiers/fenetre-ou-ecran.md` : le bloc-notes
/// posé par-dessus ne se voit pas) ; sous Windows, toujours sa fenêtre.
fn ce_qui_est_filme(fenetre_seule: bool) -> &'static str {
    match (cfg!(windows), fenetre_seule) {
        (true, _) => "sa fenêtre",
        (false, true) => "sa fenêtre seule",
        (false, false) => "son écran entier",
    }
}

/// Ce que la ligne de Filmer sait du poste, deviné en fond : VerdierCAM ouvert (et s'il note ses gestes), les écrans
/// branchés, VerdierCAM trouvé, et sa fenêtre déjà gardée par le portail.
#[derive(Clone, Copy, Debug)]
struct Devine {
    ouvert: Option<bool>,
    /// Les VerdierCAM ouverts : plusieurs, en fenêtre seule la boîte de KDE redemande lequel (`capture::Choix`).
    instances: usize,
    ecrans: usize,
    trouve: bool,
    fenetre_gardee: bool,
}

fn ligne_filmer(d: Devine, fenetre_seule: bool) -> String {
    let quoi = ce_qui_est_filme(fenetre_seule);
    if fenetre_seule && !cfg!(windows) && d.instances >= 2 {
        return format!("{} VerdierCAM ouverts : au clic, KDE demandera lequel filmer, le Monteur te dira lequel", d.instances);
    }
    let suite = match () {
        _ if fenetre_seule && !cfg!(windows) && !d.fenetre_gardee => " · la première fois, KDE demande quelle fenêtre".to_string(),
        _ if !fenetre_seule && d.ecrans >= 2 => format!(" · {} écrans : la vidéo suivra ta souris", d.ecrans),
        _ => String::new(),
    };
    match d.ouvert {
        Some(true) => format!("VerdierCAM ouvert : {quoi}, gestes notés{suite}"),
        Some(false) => format!("VerdierCAM ouvert : {quoi}, on lui demande ses gestes{suite}"),
        None if d.trouve => format!("VerdierCAM lancé et filmé : {quoi}{suite}"),
        None => "VerdierCAM introuvable : un clic demande où il est".into(),
    }
}

/// Ce que Filmer va faire, lu sur ce poste. Lent (l'enregistreur liste les écrans) : appelé en fond.
#[cfg(not(windows))]
fn deviner_filmer(gestes: &Path) -> Devine {
    let ouvert = noyau::systeme::verdiercam_ouvert(gestes);
    Devine {
        ouvert: ouvert.map(|o| o.note),
        instances: ouvert.map_or(0, |o| o.nombre),
        ecrans: capture::ecrans_branches().len(),
        trouve: noyau::systeme::verdiercam().exists(),
        fenetre_gardee: chemin_jeton_verdiercam().exists(),
    }
}

/// Sous Windows, un seul écran est filmé ; un VerdierCAM ouvert reçoit la demande de journal.
#[cfg(windows)]
fn deviner_filmer(_gestes: &Path) -> Devine {
    let ouvert = capture::fenetre_du_programme(&nom_verdiercam()).map(|_| false);
    Devine { ouvert, instances: 1, ecrans: 1, trouve: noyau::systeme::verdiercam().exists(), fenetre_gardee: true }
}

/// Le choix « Fenêtre seule » gardé (Linux) ; la première fois, l'écran entier. Sous Windows, toujours la fenêtre.
fn fenetre_seule_gardee() -> bool {
    #[cfg(not(windows))]
    return capture::cadrage_garde(&capture::chemin_fenetre_seule()) == capture::Cadrage::FenetreSeule;
    #[cfg(windows)]
    true
}

/// Le message quand Filmer VerdierCAM a démarré : ce qui est filmé, et ce qui ne le sera pas.
#[cfg(not(windows))]
fn message_filmer_verdiercam(filme: &capture::Filme, fenetre_seule: bool, premiere_fois: bool) -> String {
    match filme {
        capture::Filme::Ecrans(ecrans) => format!("On filme VerdierCAM sur {} écrans ({}) : la vidéo suivra la souris de l'un à l'autre.", ecrans.len(), ecrans.join(", ")),
        capture::Filme::Ecran(ecran) => format!(
            "On filme l'écran de VerdierCAM ({ecran}) en entier : ce que tu montres à côté, le navigateur compris, sera dans la vidéo. Pense à « Ne pas déranger » : les notifications se verraient."
        ),
        capture::Filme::Fenetre { choix: Some(c), .. } => message_choisir_verdiercam(c),
        capture::Filme::Fenetre { monteur_oublie, choix: None } => {
            let debut = if fenetre_seule {
                "On filme la fenêtre de VerdierCAM seule : ce que tu poses par-dessus (ton bloc-notes) ne sera pas dans la vidéo."
            } else {
                "On filme VerdierCAM."
            };
            // La boîte de KDE liste aussi « Monteur VerdierCAM », la fenêtre du Monteur : la nommer pour qu'on l'évite.
            let choisir = "Dans la boîte de KDE, choisis la fenêtre « VerdierCAM », pas « Monteur VerdierCAM » : elle sera reprise ensuite.";
            match (*monteur_oublie, premiere_fois) {
                (true, _) => format!("La fenêtre gardée pour VerdierCAM était celle du Monteur : oubliée. {choisir}"),
                (false, true) => format!("{debut} {choisir}"),
                (false, false) => debut.to_string(),
            }
        }
    }
}

/// PLUSIEURS VERDIERCAM (10/12/2026, Christophe : « j'ai pris la mauvaise ») : avant la boîte de KDE, lequel choisir.
#[cfg(not(windows))]
fn message_choisir_verdiercam(c: &capture::Choix) -> String {
    let n = c.nombre;
    let sinon = "Si tu prends le mauvais, le Monteur le verra dans les premières secondes et te le dira.";
    match (&c.titre, c.meme_titre) {
        (Some(t), false) => format!("{n} VerdierCAM sont ouverts : KDE va demander lequel filmer. Choisis « {t} » : c'est celui où tu travailles."),
        (Some(t), true) => format!(
            "{n} VerdierCAM sont ouverts, et celui où tu travailles porte le même titre qu'un autre (« {t} ») : la boîte de KDE ne les distingue pas. {sinon} Pour être sûr : ouvre ou enregistre ton document dans celui où tu travailles (sa fenêtre prendra le nom du fichier), ou choisis « Écran entier »."
        ),
        (None, _) => format!("{n} VerdierCAM sont ouverts : KDE va demander lequel filmer. Choisis celui où tu travailles. {sinon}"),
    }
}

/// L'IMAGE FIGÉE PENDANT LA PRISE (10/12/2026) : le message ; filmée par le portail, la fenêtre gardée est oubliée pour
/// que la boîte de KDE la redemande à la prochaine prise (`jeton`).
#[cfg(not(windows))]
fn quand_l_image_est_figee(par_le_portail: bool, jeton: &Path) -> &'static str {
    if par_le_portail {
        let _ = std::fs::remove_file(jeton);
        MESSAGE_IMAGE_FIGEE
    } else {
        MESSAGE_IMAGE_FIGEE_ECRAN
    }
}

/// La fin du message quand on filme un VerdierCAM déjà ouvert.
fn gestes_notes(note: bool) -> &'static str {
    if note {
        "Ses gestes sont notés."
    } else {
        "Il ne note pas ses gestes en cours de route (une version plus ancienne) : pour les zooms et les étiquettes, ferme-le puis Filmer."
    }
}

/// LA DEMANDE DE JOURNAL (07/12/2026, `docs/quinze-idees.md`, idée 1) : posée à un VerdierCAM déjà ouvert qui ne note
/// pas ses gestes. `depuis` : un journal écrit après cet instant est sa réponse ; `posee` : on l'attend 3 s.
struct DemandeJournal {
    gestes: PathBuf,
    depuis: std::time::SystemTime,
    posee: std::time::Instant,
    repondue: bool,
}

impl DemandeJournal {
    /// Pose la demande : VerdierCAM (celui de `pid`, s'il est connu) écrira ses gestes dans `gestes`.
    fn poser(gestes: &Path, pid: Option<u32>) -> std::io::Result<Self> {
        noyau::systeme::poser_demande_journal(gestes, pid)?;
        // Une seconde de marge : l'horloge des fichiers n'est pas toujours aussi fine que la nôtre.
        let depuis = std::time::SystemTime::now() - std::time::Duration::from_secs(1);
        Ok(Self { gestes: gestes.to_path_buf(), depuis, posee: std::time::Instant::now(), repondue: false })
    }

    /// Une fois : `Some(vrai)` quand VerdierCAM a répondu, `Some(faux)` quand il est resté muet 3 s (la demande est alors
    /// retirée : une version qui ne la connaît pas). `None` : rien de neuf.
    fn suivre(&mut self) -> Option<bool> {
        if self.repondue {
            return None;
        }
        let reponse = reponse_demande(noyau::systeme::journal_apparu(&self.gestes, self.depuis), self.posee.elapsed())?;
        self.repondue = true;
        if !reponse {
            noyau::systeme::retirer_demande_journal();
        }
        Some(reponse)
    }

    /// La prise finie : la demande retirée, VerdierCAM ferme son journal.
    fn finir(self) {
        noyau::systeme::retirer_demande_journal();
    }
}

/// Le temps laissé à VerdierCAM pour répondre à la demande : il la lit une fois par seconde.
const ATTENTE_DEMANDE_JOURNAL: std::time::Duration = std::time::Duration::from_secs(3);

/// Ce que dit le Monteur d'une demande de journal : `None` tant qu'on attend encore, `Some(vrai)` si VerdierCAM a
/// répondu, `Some(faux)` s'il est resté muet (une version qui ne connaît pas la demande).
fn reponse_demande(apparu: bool, ecoule: std::time::Duration) -> Option<bool> {
    if apparu {
        Some(true)
    } else if ecoule >= ATTENTE_DEMANDE_JOURNAL {
        Some(false)
    } else {
        None
    }
}

/// GESTES NON NOTÉS, DIT HORS DU MONTEUR (06/12/2026). Le message restait dans la fenêtre du Monteur, cachée pendant
/// qu'on filme : Christophe a filmé 30 min sans journal (« ça ne m'a pas pris tous les gestes, je ne sais pas
/// pourquoi »). Une notification le dit au moment où l'enregistrement commence.
fn prevenir_gestes(note: bool) {
    if !note {
        notification::montrer(
            "Gestes de VerdierCAM non notés",
            "Il était déjà ouvert, et sa version ne note pas ses gestes en cours de route : pas de zooms, d'étiquettes ni de temps morts coupés. Pour les avoir, arrête, ferme VerdierCAM, puis Filmer.",
        );
    }
}

/// Le programme de VerdierCAM sous Windows, `VerdierCAM.exe` : c'est à lui qu'on reconnaît sa fenêtre.
#[cfg(windows)]
fn nom_verdiercam() -> String {
    noyau::systeme::verdiercam().file_name().map_or_else(|| "VerdierCAM.exe".to_string(), |n| n.to_string_lossy().into_owned())
}

/// Sous Linux, VerdierCAM est une AppImage ou le programme d'une archive, sans extension.
const FILTRE_VERDIERCAM: Filtre = if cfg!(windows) { ("VerdierCAM", &["exe"]) } else { ("", &[]) };

/// Le dialogue de fichiers du système : celui du portail sous Linux (sous KDE, le même que
/// kdialog), celui de Windows sous Windows. Il attend le choix : à lancer hors de la fenêtre.
fn choisir_un_fichier(depart: &Path, titre: &str, (nom, extensions): Filtre) -> Option<PathBuf> {
    let mut d = rfd::FileDialog::new().set_title(titre).set_directory(depart);
    if !extensions.is_empty() {
        d = d.add_filter(nom, extensions);
    }
    d.pick_file()
}

/// La boîte « Enregistrer » : le dossier et le nom, `nom` proposé.
fn choisir_ou_ecrire(depart: &Path, titre: &str, nom: &str, (filtre, extensions): Filtre) -> Option<PathBuf> {
    rfd::FileDialog::new().set_title(titre).set_directory(depart).set_file_name(nom).add_filter(filtre, extensions).save_file()
}

/// Le fichier choisi, avec son `.monteur` s'il a été oublié.
fn avec_extension_projet(chemin: PathBuf) -> PathBuf {
    if chemin.extension().is_some_and(|e| e.eq_ignore_ascii_case("monteur")) {
        chemin
    } else {
        let mut nom = chemin.into_os_string();
        nom.push(noyau::EXTENSION_PROJET);
        PathBuf::from(nom)
    }
}

/// Le temps laissé à VerdierCAM pour ouvrir sa fenêtre : le dialogue ne liste que celles qui existent.
const DELAI_VERDIERCAM: std::time::Duration = std::time::Duration::from_secs(4);

fn chemin_voix() -> PathBuf {
    chemin_fiches().with_file_name("voix.json")
}

/// La touche qui passe la webcam en grand pendant qu'on filme (raccourci.rs).
const TOUCHE_WEBCAM: &str = if cfg!(windows) { "Windows+F11" } else { "Meta+F11" };

/// La caméra filmée avec chaque prise (ce que ffmpeg ouvre) ; pas de fichier : pas de webcam.
fn chemin_webcam() -> PathBuf {
    chemin_fiches().with_file_name("webcam")
}

/// Le message pendant qu'on choisit la fenêtre à filmer.
const MESSAGE_CHOISIR_FENETRE: &str = "Choisis la fenêtre à filmer.";
/// Sous Linux, au bout de ce temps sans fenêtre choisie, le message dit que la boîte de choix vient de KDE.
#[cfg(not(windows))]
const ATTENTE_BOITE_KDE: f64 = 12.0;
#[cfg(not(windows))]
const MESSAGE_IMAGE_FIGEE: &str = "L'image filmée ne bouge pas alors que tu travailles dans VerdierCAM : ce n'est pas la bonne fenêtre (un autre VerdierCAM ?). Arrête la prise et refais Filmer : KDE redemandera la fenêtre, choisis celle où tu travailles.";
#[cfg(not(windows))]
const MESSAGE_IMAGE_FIGEE_ECRAN: &str = "L'image filmée ne bouge pas alors que tu travailles dans VerdierCAM : regarde ce qui est filmé, puis arrête la prise et refais Filmer.";
#[cfg(not(windows))]
const MESSAGE_BOITE_KDE: &str = "Toujours pas de boîte pour choisir la fenêtre ? Elle vient de KDE : après une mise à jour, \
     elle peut ne plus s'ouvrir tant qu'on n'a pas redémarré la session. « Annuler le choix », puis redémarre.";

#[cfg(windows)]
/// Windows : la dernière fenêtre filmée (programme et titre), choisie d'avance dans la boîte du choix.
fn chemin_jeton_portail() -> PathBuf {
    chemin_fiches().with_file_name("fenetre-capture")
}

#[cfg(not(windows))]
/// Linux : où le portail garde la fenêtre de VerdierCAM, pour Filmer VerdierCAM seul. Un fichier à lui : Filmer, qui
/// demande à chaque fois, n'y touche jamais.
fn chemin_jeton_verdiercam() -> PathBuf {
    chemin_fiches().with_file_name("portail-verdiercam")
}

/// Le niveau du micro : vert, orange près de saturer, rouge saturé.
fn vu_metre(ui: &Ui, db: f32, muet: bool) {
    let (a, b) = (ui.cursor_screen_pos(), [ui.cursor_screen_pos()[0] + 110.0, ui.cursor_screen_pos()[1] + 30.0]);
    ui.dummy([110.0, 30.0]);
    let (haut, bas) = (a[1] + 10.0, b[1] - 10.0);
    let dl = ui.get_window_draw_list();
    dl.add_rect([a[0], haut], [b[0], bas], charte::c(charte::BG_INPUT)).filled(true).rounding(2.0).build();
    let part = ((db + 60.0) / 60.0).clamp(0.0, 1.0);
    let couleur = if db > -1.0 { charte::ERREUR } else if db > -6.0 { charte::ALERTE } else { charte::SUCCES };
    dl.add_rect([a[0], haut], [a[0] + 110.0 * part, bas], charte::c(couleur)).filled(true).rounding(2.0).build();
    if muet {
        ui.same_line();
        ui.align_text_to_frame_padding();
        ui.text_colored(charte::c(charte::ALERTE), "Micro muet ?");
    }
}

fn chrono_court(s: f64) -> String {
    format!("{}:{:02}", s as u64 / 60, s as u64 % 60)
}

/// Ce que la reprise des fiches a fait, au premier lancement après le rangement du 10/12/2026.
fn message_reprise(b: &noyau::dossiers_verdiercam::Bilan) -> String {
    let reunies = if b.reunies > 0 { format!(" ({} réunie(s) à celle déjà là)", b.reunies) } else { String::new() };
    format!(
        "Vidéos rangées sous ~/VerdierCAM/Vidéos : {} fiche(s) les ont suivies{reunies}, {} autre(s) chemin(s) mis à jour. L'ancien fichier est gardé : {}.",
        b.fiches,
        b.chemins,
        b.copie.display()
    )
}

fn chemin_fiches() -> PathBuf {
    noyau::systeme::donnees().join("fiches.json")
}

/// La file est arrêtée : rien ne doit en repartir. Un rendu déjà en cours, « Reprendre la file » pas encore
/// cliqué, ou une fermeture déjà demandée (point 1, relecture du 11/12/2026 : sans ce dernier cas, le rendu qui
/// se termine juste après le clic sur la croix enchaînait le suivant avant que la fenêtre ne se ferme).
fn file_arretee(rendu_en_cours: bool, file_en_pause: bool, fermeture_apres_rendu: bool) -> bool {
    rendu_en_cours || file_en_pause || fermeture_apres_rendu
}

/// L'indice du prochain travail à lancer parmi ceux qui attendent (`en_attente`, un par travail de la file) — si
/// la file n'est pas arrêtée (`file_arretee`), le premier qui attend encore.
fn prochain_a_lancer(en_attente: &[bool], rendu_en_cours: bool, file_en_pause: bool, fermeture_apres_rendu: bool) -> Option<usize> {
    if file_arretee(rendu_en_cours, file_en_pause, fermeture_apres_rendu) {
        return None;
    }
    en_attente.iter().position(|&a| a)
}

impl Monteur {
    fn new() -> Self {
        // Une demande de journal oubliée par un Monteur qui s'est mal fermé : VerdierCAM noterait ses gestes sans fin.
        if std::env::var_os("MONTEUR2_SCENARIO").is_none() {
            noyau::systeme::retirer_demande_journal();
        }
        // LES DOSSIERS DE VERDIERCAM (10/12/2026) : les fiches écrites sous les anciennes places suivent leurs vidéos
        // sous `~/VerdierCAM/Vidéos`, une copie d'avant gardée (`noyau::dossiers_verdiercam`). Pas pendant un déroulé.
        let reprise = if std::env::var_os("MONTEUR2_SCENARIO").is_none() {
            noyau::dossiers_verdiercam::reprendre_les_fiches(&chemin_fiches(), &noyau::dossiers_verdiercam::deplacements())
        } else {
            Ok(None)
        };
        // Un fichier de fiches illisible est mis de côté, jamais écrasé (comme le Monteur 1).
        let fiches = Fiches::lire(&chemin_fiches()).unwrap_or_else(|e| {
            let cote = chemin_fiches().with_extension(format!("json.abime-{}", std::process::id()));
            let _ = std::fs::rename(chemin_fiches(), &cote);
            eprintln!("Fiches illisibles ({e}) : mises de côté sous {}", cote.display());
            Fiches::default()
        });
        let copies = dossier_de_depart(&fiches);
        let dossier = Dossier::lire(&copies, &fiches);
        let racine = std::env::var_os("MONTEUR2_PROJETS").map(PathBuf::from).unwrap_or_else(noyau::projets::racine);
        let projets = noyau::projets::lister(&racine);
        let midi = midi::Midi::lancer(&chemin_fiches().with_file_name("nanokontrol2.json"));
        let message = if midi.avis.is_empty() {
            format!("{} prise(s) dans {}", dossier.prises.len(), dossier.chemin.display())
        } else {
            format!("nanokontrol2.json : {}.", midi.avis.join(" ; "))
        };
        let message = match reprise {
            Ok(Some(b)) => format!("{} {message}", message_reprise(&b)),
            Ok(None) => message,
            Err(e) => format!("Fiches non reprises vers ~/VerdierCAM/Vidéos ({e}) : elles restent comme avant. {message}"),
        };
        let miniatures = miniatures::Miniatures::lancer(dossier.prises.iter().map(|p| p.0.clone()).collect());
        Self {
            panneaux: Panneaux::new(),
            dossier,
            prise: None,
            vue: vue::Vue::new(),
            ligne: ligne::Ligne::new(),
            polices: Polices::charger(),
            message,
            gras: None,
            mono: None,
            a_ouvrir: None,
            cadre_saisi: None,
            webcam_saisie: None,
            webcam: None,
            cameras: None,
            webcam_bascules: Vec::new(),
            camera_choisie: std::fs::read_to_string(chemin_webcam()).ok().map(|t| t.trim().to_string()).filter(|t| !t.is_empty()),
            miniatures,
            fiches,
            fiches_sales: false,
            a_changer: None,
            racine,
            projets,
            copies,
            relire: false,
            ouvrir_boite: false,
            nom_projet: String::new(),
            vignette: vignette::Vignette::new(),
            bande: miniatures::Bande::vide(),
            bande_neuve: false,
            rendu: None,
            file: Vec::new(),
            fenetre_rendre: false,
            pre_choisi: 0,
            reels: None,
            devine: None,
            devine_recu: None,
            fenetre_seule: fenetre_seule_gardee(),
            voix: voix::FenetreVoix::new(&chemin_voix()),
            capture: None,
            capture_prevue: None,
            raccourci: None,
            midi,
            capture_simple: false,
            telechargement: None,
            ouvrir_modele: false,
            ouvrir_quitter: false,
            quitter: false,
            file_en_pause: false,
            fermeture_apres_rendu: false,
            // Un déroulé d'essai n'en veut pas : la boîte cacherait la fenêtre.
            ouvrir_ce_qu_il_faut: aide::a_montrer_au_lancement() && std::env::var_os("MONTEUR2_SCENARIO").is_none(),
            ouvrir_a_propos: false,
            #[cfg(windows)]
            choix_fenetre: None,
            #[cfg(windows)]
            verdiercam_lance: None,
            #[cfg(windows)]
            verdiercam_pid: None,
            a_jeter: Vec::new(),
            selection: Default::default(),
            ouvrir_corbeille: false,
            a_preparer: None,
            sans_ranger: None,
            nom_a_proposer: None,
            ouvrir_boite_nom: false,
            noms_proposes: Vec::new(),
            rangement_propose: None,
            ouvrir_boite_ranger: false,
            demande_journal: None,
            cherche: String::new(),
            phrase_suivie: None,
            youtube: youtube::Youtube::new(),
            montrer_youtube: false,
            montrer_texte: false,
            montrer_vignette: false,
            envoi: None,
            regarde: std::time::Instant::now(),
            prise_choisie: None,
            projet_choisi: None,
            projet_a_ecrire: None,
            verdiercam_choisi: None,
            import: None,
            scenario: scenario::Scenario::depuis_l_environnement(),
        }
    }

    fn ecrire_fiches(&mut self) {
        self.fiches_sales = false;
        if let Err(e) = self.fiches.ecrire(&chemin_fiches(), &noyau::videos::dossier_defaut(), &noyau::videos::rangement_defaut()) {
            self.message = format!("Fiches non écrites : {e}");
        }
    }

    fn changer_de_dossier(&mut self, chemin: PathBuf) {
        self.dossier = Dossier::lire(&chemin, &self.fiches);
        self.selection.garder(&self.chemins_des_prises());
        self.projets = noyau::projets::lister(&self.racine);
        self.relire = true;
    }

    /// La prise ouverte part dans le projet `nom`, avec tout ce qui l'accompagne.
    /// Le dossier affiché, dans le gestionnaire de fichiers.
    fn ouvrir_le_dossier(&mut self) {
        if let Err(e) = opener::open(&self.dossier.chemin) {
            self.message = format!("Dossier non ouvert : {e}");
        }
    }

    fn ranger_dans_un_projet(&mut self, nom: &str) {
        let Some(mut p) = self.prise.take() else { return };
        if let Some(e) = p.ecrire_si_besoin(true) {
            self.message = e;
        }
        let video = p.video.clone();
        drop(p);
        self.vue.oublier_source();
        self.ecrire_fiches();
        match noyau::projets::ranger_dans_un_projet(&mut self.fiches, &chemin_fiches(), &video, &self.racine, nom) {
            Ok(nouvelle) => {
                let dossier = nouvelle.parent().unwrap_or(&self.racine).to_path_buf();
                self.message = format!("Projet « {} » : la prise et ses fichiers sont maintenant dans {}.", nom.trim(), dossier.display());
                self.changer_de_dossier(dossier);
                self.a_ouvrir = Some(nouvelle);
            }
            Err(e) => {
                self.message = e.0;
                self.a_ouvrir = Some(video);
            }
        }
    }

    /// ENREGISTRER LE PROJET : LE DOSSIER ET LE NOM SE CHOISISSENT (25/11/2026, Christophe : « je voudrais pouvoir
    /// choisir le dossier et le nom du projet, là de base c'est le nom de la capture vidéo »). La première fois (ou
    /// `demander`, « Enregistrer le projet sous… »), la boîte s'ouvre, le titre de la vidéo proposé ; ensuite le projet
    /// s'écrit au même endroit sans rien demander. Le `<vidéo>.monteur` d'à côté de la prise s'écrit toujours aussi.
    fn enregistrer_projet(&mut self, demander: bool) {
        self.proposer_le_nom();
        let Some(p) = &self.prise else { return };
        let cle = noyau::videos::cle(&p.video);
        let fiche = self.fiches.fiches.get(&cle).cloned().unwrap_or_default();
        if !demander && !fiche.projet.is_empty() {
            self.enregistrer_vers(Some(&PathBuf::from(&fiche.projet)));
            return;
        }
        let deja = (!fiche.projet.is_empty()).then(|| PathBuf::from(&fiche.projet));
        let depart = deja
            .as_ref()
            .and_then(|c| c.parent().map(Path::to_path_buf))
            .or_else(|| self.fiches.projets.clone())
            .filter(|d| d.is_dir())
            .unwrap_or_else(|| p.dossier().to_path_buf());
        let titre = noyau::description::Description::lire(&noyau::chemin_derive(&p.video, noyau::SUFFIXE_DESCRIPTION)).map(|d| d.titre).unwrap_or_default();
        let vignette = [fiche.titre.trim(), fiche.sous_titre.trim()].iter().filter(|t| !t.is_empty()).copied().collect::<Vec<_>>().join(" - ");
        let nom = deja
            .as_ref()
            .and_then(|c| c.file_name().map(|n| n.to_string_lossy().into_owned()))
            .or_else(|| [titre, vignette].into_iter().find_map(|t| noyau::projets::nom_de_projet(&t.replace(['\\', ':', '*', '?', '"', '<', '>', '|'], " "))).map(|n| n + noyau::EXTENSION_PROJET))
            .unwrap_or_else(|| noyau::chemin_derive(&p.video, noyau::EXTENSION_PROJET).file_name().unwrap_or_default().to_string_lossy().into_owned());
        let (envoi, recu) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = envoi.send(choisir_ou_ecrire(&depart, "Enregistrer le projet", &nom, FILTRE_PROJETS));
        });
        self.projet_a_ecrire = Some(recu);
        self.message = "Choisis le dossier et le nom du projet…".into();
    }

    /// Le fichier choisi dans la boîte : retenu pour cette prise, puis écrit.
    fn projet_choisi_pour_ecrire(&mut self, chemin: PathBuf) {
        let Some(p) = &self.prise else { return };
        let chemin = avec_extension_projet(chemin);
        self.fiches.fiches.entry(noyau::videos::cle(&p.video)).or_default().projet = chemin.to_string_lossy().into_owned();
        self.fiches.projets = chemin.parent().map(Path::to_path_buf);
        self.fiches_sales = true;
        self.enregistrer_vers(Some(&chemin));
    }

    /// Écrit tout : le montage, les fiches, et le fichier projet `<vidéo>.monteur`.
    fn enregistrer(&mut self) {
        self.enregistrer_vers(None);
    }

    /// `aussi` : le fichier projet choisi, écrit en plus de celui d'à côté de la vidéo.
    fn enregistrer_vers(&mut self, aussi: Option<&Path>) {
        if self.fiches_sales {
            self.ecrire_fiches();
        }
        let Some(p) = &mut self.prise else { return };
        if let Some(e) = p.ecrire_si_besoin(true) {
            self.message = e;
            return;
        }
        let description = noyau::description::Description::lire(&noyau::chemin_derive(&p.video, noyau::SUFFIXE_DESCRIPTION)).unwrap_or_default();
        let projet = noyau::projet::Projet {
            video: p.video.clone(),
            fiche: self.fiches.fiches.get(&noyau::videos::cle(&p.video)).cloned().unwrap_or_default(),
            description,
            montage: Some(p.montage.en_valeur()),
            taille: std::fs::metadata(&p.video).map_or(0, |m| m.len()),
            ..Default::default()
        };
        let chemin = noyau::chemin_dans_le_projet(&p.video, noyau::EXTENSION_PROJET);
        self.message = match projet.ecrire(&chemin, env!("CARGO_PKG_VERSION")) {
            Ok(()) => format!("Projet enregistré : {}", chemin.display()),
            Err(e) => format!("Projet non écrit : {e}"),
        };
        if let Some(choisi) = aussi.filter(|c| *c != chemin) {
            self.message = match projet.ecrire(choisi, env!("CARGO_PKG_VERSION")) {
                Ok(()) => format!("Projet enregistré : {}", choisi.display()),
                Err(e) => format!("Projet non écrit ({}) : {e}", choisi.display()),
            };
        }
    }

    /// Un projet tout neuf : la prise d'OBS ouverte y part ; sinon, un dossier vide où en ajouter.
    fn nouveau_projet(&mut self, nom: &str) {
        let hors_projet = self.prise.as_ref().is_some_and(|p| !p.dossier().starts_with(&self.racine));
        if hors_projet {
            self.ranger_dans_un_projet(nom);
            return;
        }
        let Some(nom) = noyau::projets::nom_de_projet(nom) else { return };
        let dossier = self.racine.join(&nom);
        if let Err(e) = std::fs::create_dir_all(&dossier) {
            self.message = format!("{} : {e}", dossier.display());
            return;
        }
        self.fermer_prise();
        self.changer_de_dossier(dossier);
        self.message = format!("Projet « {nom} » créé dans {} : Fichier › Ajouter une prise au projet.", self.dossier.chemin.display());
    }

    /// « Préparer le montage ». UNE VIDÉO, UN DOSSIER (10/12/2026) : une prise neuve de Copies d'écran part d'abord
    /// dans un projet à elle (`projets::a_ranger_d_office`), puis se prépare là, une fois rouverte.
    fn lancer_la_preparation(&mut self) {
        let Some(p) = &self.prise else { return };
        if p.preparation.is_some() {
            return;
        }
        let video = p.video.clone();
        // Un rendu ou un envoi en cours lit les fichiers de la prise : rien ne bouge pendant ce temps.
        if !self.occupe() && self.sans_ranger.as_ref() != Some(&video) && noyau::projets::a_ranger_d_office(&video, &self.copies) {
            self.ranger_d_office(true);
            return;
        }
        if let Some(p) = &mut self.prise {
            p.preparer();
            self.message = "Préparation en cours : voix, mouvement de l'image, gestes, silences…".into();
        }
    }

    /// Le titre d'une vidéo : celui de sa description YouTube, sinon celui de sa vignette.
    fn titre_de(&self, video: &Path) -> String {
        noyau::description::Description::lire(&noyau::chemin_derive(video, noyau::SUFFIXE_DESCRIPTION))
            .ok()
            .map(|d| d.titre)
            .filter(|t| !t.trim().is_empty())
            .or_else(|| self.fiches.fiches.get(&noyau::videos::cle(video)).map(|f| f.titre.clone()))
            .unwrap_or_default()
    }

    /// RANGER CETTE VIDÉO DANS SON DOSSIER : une prise d'avant, une à la fois, après une confirmation qui dit ce qui part
    /// où. Jamais en masse.
    fn proposer_le_rangement(&mut self) {
        let Some(p) = &self.prise else { return };
        if !p.montage.insertions.is_empty() {
            self.message = "Cette prise a des vidéos insérées : elle reste où elle est.".into();
            return;
        }
        if self.occupe() {
            self.message = "Un rendu ou un envoi est en cours : attends sa fin.".into();
            return;
        }
        let titre = self.titre_de(&p.video);
        self.rangement_propose = Some(noyau::projets::plan_d_office(&p.video, &self.racine, &titre));
        self.ouvrir_boite_ranger = true;
    }

    /// LE NOM DU DOSSIER, UNE FOIS LE TITRE ÉCRIT : un projet rangé encore nommé d'office (« 2026-12-09 14-40 ») se voit
    /// proposer « 2026-12-09 <titre> », le titre de la description, sinon celui de la vignette. Une fois par dossier
    /// depuis l'ouverture du Monteur ; « Garder » ne le redemande plus jamais.
    fn proposer_le_nom(&mut self) {
        let Some(p) = &self.prise else { return };
        let dossier = p.dossier().to_path_buf();
        if self.occupe() || !dossier.starts_with(&self.racine) || self.noms_proposes.contains(&dossier) {
            return;
        }
        let titre = self.titre_de(&p.video);
        if let Some(nom) = noyau::projets::nom_propose(&dossier, &titre) {
            self.noms_proposes.push(dossier.clone());
            self.nom_a_proposer = Some((dossier, nom));
            self.ouvrir_boite_nom = true;
        }
    }

    /// « Renommer » : le dossier prend le nom proposé, la prise s'y rouvre.
    fn renommer_le_projet(&mut self) {
        let Some((dossier, nom)) = self.nom_a_proposer.take() else { return };
        if self.occupe() {
            self.message = "Un rendu ou un envoi est en cours : le dossier garde son nom pour l'instant.".into();
            return;
        }
        let video = self.lacher_la_prise();
        match noyau::projets::renommer(&mut self.fiches, &chemin_fiches(), &dossier, &nom) {
            Ok(nouveau) => {
                self.message = format!("Dossier renommé : Projets › {nom}.");
                self.noms_proposes.push(nouveau.clone());
                self.changer_de_dossier(nouveau.clone());
                self.a_ouvrir = video.and_then(|v| v.file_name().map(|n| nouveau.join(n)));
            }
            Err(e) => {
                self.message = format!("Dossier non renommé : {}", e.0);
                self.a_ouvrir = video;
            }
        }
    }

    /// Avant de déplacer la prise ouverte : son montage et sa description en attente écrits, la prise fermée, les fiches
    /// écrites. Rend le chemin de la vidéo.
    fn lacher_la_prise(&mut self) -> Option<PathBuf> {
        let mut p = self.prise.take()?;
        if let Some(e) = p.ecrire_si_besoin(true) {
            self.message = e;
        }
        if let Some(e) = self.youtube.ecrire_si_besoin(true) {
            self.message = e;
        }
        let video = p.video.clone();
        drop(p);
        self.vue.oublier_source();
        self.ecrire_fiches();
        Some(video)
    }

    /// Un rendu, un envoi ou un rendu en attente : les fichiers des prises ne doivent pas bouger.
    fn occupe(&self) -> bool {
        self.rendu.is_some() || self.envoi.is_some() || self.file.iter().any(|t| matches!(t.etat, EtatTravail::Attente))
    }

    /// La prise ouverte part dans un projet à elle, nommé d'après sa date et son titre ; `preparer` : la préparation
    /// se lance une fois la prise rouverte là-bas. Si elle ne peut pas partir, elle reste, et se prépare où elle est.
    fn ranger_d_office(&mut self, preparer: bool) {
        let Some(video) = self.lacher_la_prise() else { return };
        let titre = self.titre_de(&video);
        let suite = if preparer { " Préparation en cours…" } else { "" };
        match noyau::projets::ranger_d_office(&mut self.fiches, &chemin_fiches(), &video, &self.racine, &titre) {
            Ok(nouvelle) => {
                let dossier = nouvelle.parent().unwrap_or(&self.racine).to_path_buf();
                let nom = dossier.file_name().unwrap_or_default().to_string_lossy().into_owned();
                self.message = format!("Rangée dans Projets › {nom}, avec tout ce qui l'accompagne (Fichier › Remettre dans Copies d'écran la remet).{suite}");
                self.changer_de_dossier(dossier);
                self.a_ouvrir = Some(nouvelle.clone());
                if preparer {
                    self.a_preparer = Some(nouvelle);
                }
            }
            Err(e) => {
                self.message = format!("La prise reste dans Copies d'écran : {}.{suite}", e.0);
                self.sans_ranger = Some(video.clone());
                if video.exists() {
                    self.a_ouvrir = Some(video.clone());
                    if preparer {
                        self.a_preparer = Some(video);
                    }
                }
            }
        }
    }

    /// REMETTRE DANS COPIES D'ÉCRAN : la prise ouverte quitte son projet avec tout ce qui l'accompagne, chaque fichier
    /// revenant à côté d'elle. Le dossier du projet s'en va s'il ne tient plus aucun fichier. Une prise qui a des
    /// vidéos insérées reste : elles vivent dans le projet.
    fn remettre_dans_copies(&mut self) {
        let Some(p) = &self.prise else { return };
        if self.occupe() {
            self.message = "Un rendu ou un envoi est en cours : attends sa fin.".into();
            return;
        }
        if !p.montage.insertions.is_empty() {
            self.message = "Cette prise a des vidéos insérées, rangées dans le projet : elle y reste.".into();
            return;
        }
        let projet = p.dossier().to_path_buf();
        let Some(video) = self.lacher_la_prise() else { return };
        match noyau::videos::deplacer(&mut self.fiches, &chemin_fiches(), &video, &self.copies) {
            Ok(nouvelle) => {
                let retire = noyau::rangement::retirer_si_vide(&projet);
                self.message = format!(
                    "Remise dans Copies d'écran, avec tout ce qui l'accompagne.{}",
                    if retire { " Le dossier du projet, vide, est retiré." } else { "" }
                );
                self.sans_ranger = Some(nouvelle.clone());
                self.changer_de_dossier(self.copies.clone());
                self.a_ouvrir = Some(nouvelle);
            }
            Err(e) => {
                self.message = e.0;
                if video.exists() {
                    self.a_ouvrir = Some(video);
                }
            }
        }
    }

    /// Retour à Copies d'écran : ce qu'on filme ensuite n'ira pas dans le projet.
    fn fermer_projet(&mut self) {
        self.fermer_prise();
        self.changer_de_dossier(self.copies.clone());
        self.message = "Projet fermé : les prochaines prises arrivent dans Copies d'écran.".into();
    }

    fn fermer_prise(&mut self) {
        if let Some(mut p) = self.prise.take()
            && let Some(e) = p.ecrire_si_besoin(true)
        {
            self.message = e;
        }
        if self.fiches_sales {
            self.ecrire_fiches();
        }
        self.vue.oublier_source();
    }

    /// Rend la prise ouverte en fond, telle qu'elle est maintenant.
    /// Le rendu de toujours, sans passer par la fenêtre.
    fn rendre(&mut self) {
        self.mettre_en_file(0, false);
    }

    /// `devant` : avant ceux qui attendent. Il part aussitôt si rien ne tourne.
    fn mettre_en_file(&mut self, pre: usize, devant: bool) {
        self.enregistrer();
        let Some(p) = &self.prise else { return };
        let travail = Travail {
            nom: miniatures::nom_lisible(&p.video.file_stem().unwrap_or_default().to_string_lossy()),
            video: p.video.clone(),
            montage: p.montage.clone(),
            voix: self.voix.reglages.clone(),
            pre,
            etat: EtatTravail::Attente,
            reel: None,
        };
        let rang = if devant { self.file.iter().position(|t| matches!(t.etat, EtatTravail::Attente)).unwrap_or(self.file.len()) } else { self.file.len() };
        self.file.insert(rang, travail);
        self.lancer_suivant();
        self.message = "Rendu en file : tu peux continuer à monter pendant ce temps.".into();
    }

    fn lancer_suivant(&mut self) {
        let en_attente: Vec<bool> = self.file.iter().map(|t| matches!(t.etat, EtatTravail::Attente)).collect();
        let Some(i) = prochain_a_lancer(&en_attente, self.rendu.is_some(), self.file_en_pause, self.fermeture_apres_rendu) else { return };
        let t = &mut self.file[i];
        t.etat = EtatTravail::EnCours;
        let (video, montage, voix, pre) = (t.video.clone(), t.montage.clone(), t.voix.clone(), noyau::prereglages::PREREGLAGES[t.pre]);
        let reel = t.reel.clone();
        let suivi = Arc::new(rendu::Suivi::default());
        let (envoi, fin) = mpsc::channel();
        let s = suivi.clone();
        let nom = t.nom.clone();
        let fil = std::thread::spawn(move || {
            // UN RENDU PLUS RAPIDE (08/12/2026, `docs/quinze-idees.md`, idée 8) : l'encodeur de la carte graphique, essayé
            // une fois au premier rendu puis retenu ; x264 s'il n'y en a pas, ou s'il a échoué une fois. Un réel (un
            // filtre d'image) ne retente plus la carte une fois qu'elle a échoué dessus cette séance (11/12/2026).
            let encodeur = noyau::encodeur::encodeur_pour_filtre(reel.is_some());
            if let Ok(mut e) = s.encodeur.lock() {
                *e = encodeur;
            }
            // Point 2 (relecture du 11/12/2026) : un réel se sait par `reel.is_some()`, avant qu'il ne soit
            // consommé par le `match` ci-dessous.
            let est_reel = reel.is_some();
            let fait = match reel {
                // Le recadrage d'un réel est calculé : le préréglage n'a que des textes fixes. Quelques octets
                // laissés à chaque réel rendu, le temps que le Monteur reste ouvert.
                Some((suffixe, filtre)) => {
                    let pre = noyau::prereglages::Prereglage { image: Some(Box::leak(filtre.into_boxed_str())), duree_max: None, ..pre };
                    let sortie = noyau::chemin_dans_le_projet(&video, &suffixe);
                    rendu::rendre(&video, &montage, &voix, &pre, &sortie, &s)
                        .map(|()| format!("Réel rendu : {}.", sortie.file_name().unwrap_or_default().to_string_lossy()))
                }
                None => rendu::monter(&video, &montage, &voix, &pre, &s),
            };
            let fait = if s.repli.load(std::sync::atomic::Ordering::Relaxed) {
                // Point 2 (relecture du 11/12/2026) : retenu sur le disque, pour tous les rendus suivants, SEULEMENT
                // hors réel — un réel ne retient l'échec que pour la séance (`VAAPI_AVEC_FILTRE_ECHOUE`, posé dans
                // `rendu::rendre`) ; l'écrire ici aussi aurait privé les rendus YouTube de la carte pour toujours à
                // cause d'un filtre qui, lui, ne la concerne pas.
                if !est_reel {
                    noyau::encodeur::retenir_x264();
                }
                let message = if est_reel {
                    "L'encodeur de la carte graphique a échoué pour ce réel : repris avec x264, sans toucher au choix des autres rendus."
                } else {
                    "L'encodeur de la carte graphique a échoué : rendu refait avec x264, qui servira désormais."
                };
                fait.map(|t| format!("{t} ({message})"))
            } else {
                fait
            };
            let _ = envoi.send(fait.map_err(|e| e.0));
        });
        self.rendu = Some(RenduEnCours { nom, suivi, fin, fil, debut: std::time::Instant::now(), images: None });
    }

    /// Préréglages à gauche, ce qu'ils font à droite, la file en bas.
    fn panneau_rendre(&mut self, ui: &Ui) {
        use noyau::prereglages::PREREGLAGES;
        let bas = 190.0 + 6.0 * self.file.len().min(4) as f32;
        let haut = (ui.content_region_avail()[1] - bas).max(180.0);
        ui.child_window("presets").size([280.0, haut]).build(ui, || {
            ui.text_colored(charte::c(charte::TEXT_2), "Préréglages");
            for (i, p) in PREREGLAGES.iter().enumerate() {
                if ui.selectable_config(format!("##pre{i}")).selected(self.pre_choisi == i).size([0.0, 52.0]).build() {
                    self.pre_choisi = i;
                }
                let a = ui.item_rect_min();
                let dl = ui.get_window_draw_list();
                dl.add_text([a[0] + 8.0, a[1] + 6.0], charte::c(charte::TEXT), p.nom);
                let petit: String = p.detail.chars().take(44).collect();
                dl.add_text([a[0] + 8.0, a[1] + 28.0], charte::c(charte::TEXT_2), petit);
            }
        });
        ui.same_line();
        let pre = PREREGLAGES[self.pre_choisi];
        // AVANT DE RENDRE (07/12/2026, idée 4) : ce qui manque à la vidéo pour YouTube, en rouge, avant de lancer.
        let manques = self.prise.as_ref().map_or_else(Vec::new, |p| {
            let fiche = self.fiches.fiches.get(&noyau::videos::cle(&p.video));
            let etat = noyau::avant_rendre::EtatPrise {
                vignette_ecrite: noyau::chemin_derive(&p.video, noyau::SUFFIXE_PNG).exists(),
                titre: fiche.map(|f| f.titre.clone()).unwrap_or_default(),
                carton: p.montage.reglages.carton_fin,
                sous_titres: p.montage.sous_titres.len(),
                texte_relu: fiche.is_some_and(|f| f.texte_relu),
            };
            noyau::avant_rendre::manques(&etat, pre.youtube)
        });
        ui.child_window("details").size([0.0, haut]).border(true).build(ui, || {
            if !manques.is_empty() {
                ui.text("Avant de rendre");
                for m in &manques {
                    use noyau::avant_rendre::Manque;
                    ui.text_colored(charte::c(charte::ERREUR), m.texte());
                    ui.same_line();
                    let _id = ui.push_id(m.texte());
                    let (bouton, aide) = match m {
                        Manque::Vignette | Manque::Titre => ("Écrire la vignette", "Ouvre l'onglet Vignette."),
                        Manque::Carton => ("Le remettre", "Coche le carton de fin, comme dans les réglages du montage."),
                        Manque::TexteNonRelu => ("Relire", "Ouvre le panneau Texte : un clic va à la phrase."),
                    };
                    if ui.small_button(bouton) {
                        match m {
                            Manque::Vignette | Manque::Titre => self.montrer_vignette = true,
                            Manque::TexteNonRelu => self.montrer_texte = true,
                            Manque::Carton => {
                                if let Some(p) = &mut self.prise {
                                    p.retenir();
                                    p.montage.reglages.carton_fin = true;
                                    p.modifie();
                                }
                            }
                        }
                    }
                    if ui.is_item_hovered() {
                        ui.tooltip_text(aide);
                    }
                }
                ui.text_colored(charte::c(charte::TEXT_2), "Tu peux rendre quand même.");
                ui.spacing();
            }
            let ligne = |nom: &str, valeur: String| {
                ui.text_colored(charte::c(charte::TEXT_2), nom);
                ui.same_line_with_pos(130.0);
                ui.text(valeur);
            };
            let v = &self.voix.reglages;
            ui.text("Image");
            ligne("Réglage", pre.detail.to_string());
            ligne("Codeur", pre.x264.map_or("GIF".to_string(), |(crf, vitesse)| format!("H.264 x264 · qualité {crf} · {vitesse}")));
            ui.spacing();
            ui.text("Son");
            if pre.son {
                ligne("Niveau visé", if v.niveau { format!("{:.0} LUFS · crête {:.1} dB", v.niveau_lufs, v.crete_db) } else { "non réglé".to_string() });
                ligne("Voix", if v.filtres(false).is_some() { "nettoyée".to_string() } else { "telle quelle".to_string() });
            } else {
                ligne("Son", "aucun".to_string());
            }
            if ui.small_button("Nettoyer la voix…") {
                self.voix.ouvrir();
            }
            ui.spacing();
            ui.text("À côté de la vidéo");
            ligne("Vignette en tête", if pre.youtube { "3 s, si elle est écrite".to_string() } else { "non".to_string() });
            ligne("Chapitres", "onglet YouTube".to_string());
            if let Some(d) = pre.duree_max {
                ligne("Durée", format!("{d:.0} s au plus"));
            }
            ui.spacing();
            let sortie = self.prise.as_ref().map_or("ouvre une prise".to_string(), |p| noyau::chemin_dans_le_projet(&p.video, pre.suffixe).display().to_string());
            ui.text_colored(charte::c(charte::TEXT_2), "Sortie");
            ui.text_wrapped(sortie);
        });
        ui.spacing();
        ui.text_colored(charte::c(charte::TEXT_2), "File d'attente : les rendus tournent en fond, tu continues à monter.");
        // LA FILE S'ARRÊTE AVEC LE RENDU (11/12/2026) : « Arrêter le rendu » met la file en pause, ceux qui
        // attendaient ne partent plus tout seuls ; il faut le redire explicitement pour les reprendre.
        if self.file_en_pause {
            ui.same_line();
            ui.text_colored(charte::c(charte::ALERTE), "en pause");
            if self.file.iter().any(|t| matches!(t.etat, EtatTravail::Attente)) {
                ui.same_line();
                if ui.small_button("Reprendre la file") {
                    self.file_en_pause = false;
                    self.lancer_suivant();
                }
            }
        }
        let mut retirer = None;
        ui.child_window("file").size([0.0, -40.0]).border(true).build(ui, || {
            if self.file.is_empty() {
                ui.text_colored(charte::c(charte::TEXT_DISABLED), "Rien pour l'instant.");
            }
            for (i, t) in self.file.iter().enumerate() {
                let _id = ui.push_id(i as i32);
                ui.text(&t.nom);
                ui.same_line_with_pos(240.0);
                ui.text_colored(charte::c(charte::TEXT_2), PREREGLAGES[t.pre].nom);
                ui.same_line_with_pos(430.0);
                match t.etat {
                    EtatTravail::Attente => {
                        ui.text_colored(charte::c(charte::TEXT_2), "en attente");
                        ui.same_line();
                        if ui.small_button("Retirer") {
                            retirer = Some(i);
                        }
                    }
                    EtatTravail::EnCours => {
                        let f = self.rendu.as_ref().map_or(0.0, |r| r.suivi.fraction());
                        ui.progress_bar(f as f32).size([200.0, 16.0]).build();
                        ui.same_line();
                        // Avant la première image, DeepFilterNet débruite la voix (1 min 20 pour 40 min), puis le son de toute
                        // la prise s'écoute (1 à 2 min) : un temps
                        // restant tiré de 0 % grimpait sans fin (25/11/2026, « c'est normal que ça tourne comme ça ? »).
                        let etape = match &self.rendu {
                            Some(r) if r.suivi.vignette.load(std::sync::atomic::Ordering::Relaxed) => "100 % · vignette en tête…".to_string(),
                            Some(r) if r.suivi.carton.load(std::sync::atomic::Ordering::Relaxed) => "100 % · carton de fin en queue…".to_string(),
                            Some(r) => match r.images {
                                Some(depuis) if f > 0.0 => format!("{:.0} % · reste {}", f * 100.0, chrono_court(depuis.elapsed().as_secs_f64() * (1.0 - f) / f.max(0.01))),
                                _ if r.suivi.debruitage.load(std::sync::atomic::Ordering::Relaxed) => "débruitage de la voix…".to_string(),
                                _ => "mesure du son…".to_string(),
                            },
                            None => String::new(),
                        };
                        ui.text_colored(charte::c(charte::CHIFFRE_SAISIE), etape);
                    }
                    EtatTravail::Fini { secondes, erreur: None } => ui.text_colored(charte::c(charte::SUCCES_TEXTE), format!("fini en {}", chrono_court(secondes))),
                    // La cause en entier, pliée : la barre d'état la perdait au premier message suivant.
                    EtatTravail::Fini { erreur: Some(ref e), .. } if e == "Rendu arrêté." => ui.text_colored(charte::c(charte::TEXT_2), "arrêté"),
                    EtatTravail::Fini { erreur: Some(ref e), .. } => {
                        let _plie = ui.push_text_wrap_pos(0.0);
                        ui.text_colored(charte::c(charte::ERREUR), format!("échec : {e}"));
                    }
                }
            }
        });
        if let Some(i) = retirer {
            self.file.remove(i);
        }
        let pret = self.prise.is_some();
        if ui.button_with_size("Ajouter à la file", [170.0, 30.0]) && pret {
            self.mettre_en_file(self.pre_choisi, false);
        }
        ui.same_line();
        if ui.button_with_size("Rendre maintenant", [170.0, 30.0]) && pret {
            self.mettre_en_file(self.pre_choisi, true);
        }
    }

    /// LES RÉELS PROPOSÉS TOUT SEULS (07/12/2026, `docs/quinze-idees.md`, idée 11) : 3 à 5 extraits de 20 à 60 s, bornés
    /// aux phrases, chacun avec son accroche. On coche, puis « Rendre les réels » les met en file, en 1080 × 1920.
    fn panneau_reels(&mut self, ui: &Ui) {
        let Some(p) = &mut self.prise else {
            ui.text_colored(charte::c(charte::TEXT_2), "Choisir une prise à gauche.");
            return;
        };
        if p.montage.sous_titres.is_empty() {
            ui.text_wrapped("Il faut d'abord les sous-titres : « Préparer le montage » les écrit. Un réel commence et finit avec une phrase.");
            return;
        }
        let a_jour = self.reels.as_ref().is_some_and(|r| r.video == p.video && r.version == p.version);
        if !a_jour {
            let decalage_reglage = p.montage.reglages.decalage_journal;
            let precedent = self.reels.take();
            let avant = precedent.as_ref().filter(|r| r.video == p.video).map(|r| r.extraits.clone()).unwrap_or_default();
            // UN RECADRAGE QUI SUIT L'ACTION, PAS SEULEMENT LES ZOOMS (11/12/2026 : sans zoom ni clic sur un passage,
            // le cadrage retombait au milieu, une bande fixe pendant tout le réel). Point 3 (relecture du 11/12/2026) :
            // relire le journal entier (`trouver_journal` + `lire_gestes`) est coûteux, et tournait ici dans le fil de
            // l'interface à CHAQUE édition du montage (`version` bouge à chaque frappe) ; `souris` n'est donc relue
            // que si la vidéo ou le décalage du journal ont changé depuis la dernière fois, et gardée sinon.
            let souris = match precedent {
                Some(r) if r.video == p.video && r.decalage_journal == decalage_reglage => r.souris,
                _ => {
                    let dossiers = noyau::rangement::dossiers_du_journal(&p.video, &chemin_fiches().with_file_name("gestes"));
                    noyau::journal::trouver_journal(&p.video, p.montage.duree, &dossiers)
                        .map(|j| {
                            let decalage = j.decalage(&p.video, p.montage.duree) + decalage_reglage;
                            noyau::analyse::lire_gestes(&j, decalage, p.montage.largeur as f64, p.montage.hauteur as f64).souris
                        })
                        .unwrap_or_default()
                }
            };
            let extraits = noyau::reels::proposer_avec_souris(&p.montage, &p.mouvement, &souris)
                .into_iter()
                .map(|e| {
                    let coche = avant.iter().find(|(a, _)| a.debut == e.debut && a.fin == e.fin).is_none_or(|(_, c)| *c);
                    (e, coche)
                })
                .collect();
            self.reels = Some(Reels { video: p.video.clone(), version: p.version, decalage_journal: decalage_reglage, souris, extraits });
        }
        let Some(reels) = &mut self.reels else { return };
        if reels.extraits.is_empty() {
            ui.text_wrapped("Aucun passage de 20 à 60 s qui commence et finit avec une phrase : la prise est trop courte, ou ses sous-titres n'ont pas de points.");
            return;
        }
        ui.text_wrapped("Les passages qui tiennent tout seuls, les meilleurs d'abord : un chiffre ou une mesure dite, des gestes, un zoom, la pièce qui apparaît. Décoche ceux que tu ne veux pas.");
        if p.mouvement.is_empty() {
            ui.text_colored(charte::c(charte::TEXT_2), "Après « Préparer le montage », la pièce qui apparaît compte aussi.");
        }
        ui.spacing();
        let mut aller = None;
        ui.child_window("liste_reels").size([0.0, -40.0]).border(true).build(ui, || {
            for (i, (e, coche)) in reels.extraits.iter_mut().enumerate() {
                let _id = ui.push_id(i as i32);
                ui.checkbox("##garder", coche);
                ui.same_line();
                let duree = noyau::reels::duree_montee_entre(&p.montage, e.debut, e.fin);
                ui.text(format!("Réel {} · {} → {} · {:.0} s", i + 1, etat::temps(e.debut), etat::temps(e.fin), duree));
                ui.same_line();
                if ui.small_button("Voir") {
                    aller = Some(e.debut);
                }
                if ui.is_item_hovered() {
                    ui.tooltip_text("Met la tête de lecture au début du passage.");
                }
                ui.indent();
                ui.text_colored(charte::c(charte::TEXT_2), format!("« {} »", e.accroche));
                ui.unindent();
                ui.spacing();
            }
        });
        if let Some(a) = aller {
            p.lecteur.aller_a(a);
        }
        let choisis: Vec<(usize, noyau::reels::Extrait)> =
            reels.extraits.iter().enumerate().filter(|(_, (_, c))| *c).map(|(i, (e, _))| (i + 1, e.clone())).collect();
        let libelle = format!("Rendre les {} réels##rendre_reels", choisis.len());
        if ui.button_with_size(if choisis.len() == 1 { "Rendre le réel##rendre_reels" } else { &libelle }, [220.0, 30.0]) && !choisis.is_empty() {
            self.mettre_reels_en_file(&choisis);
        }
        if ui.is_item_hovered() {
            ui.tooltip_text("En file, comme les autres rendus : 1080 × 1920, gros sous-titres, sans vignette ni carton. Chacun s'écrit à côté de la prise.");
        }
    }

    fn mettre_reels_en_file(&mut self, choisis: &[(usize, noyau::reels::Extrait)]) {
        self.enregistrer();
        let Some(p) = &self.prise else { return };
        let court = noyau::prereglages::PREREGLAGES.iter().position(|r| r.suffixe == noyau::SUFFIXE_COURT).unwrap_or(0);
        let nom = miniatures::nom_lisible(&p.video.file_stem().unwrap_or_default().to_string_lossy());
        for (rang, e) in choisis {
            let filtre = noyau::reels::cadre_vertical(e.centre, p.montage.largeur, p.montage.hauteur).0;
            self.file.push(Travail {
                nom: format!("{nom} · réel {rang}"),
                video: p.video.clone(),
                montage: noyau::reels::montage_du_reel(&p.montage, e),
                voix: self.voix.reglages.clone(),
                pre: court,
                etat: EtatTravail::Attente,
                reel: Some((noyau::reels::suffixe(*rang), filtre)),
            });
        }
        self.lancer_suivant();
        self.message = format!("{} réel(s) en file : tu peux continuer à monter pendant ce temps.", choisis.len());
    }

    /// Lance l'envoi de la prise ouverte, en privé.
    fn envoyer(&mut self) {
        let Some(p) = &self.prise else { return };
        let Some(montee) = youtube::Youtube::a_envoyer(&p.video) else {
            self.message = "Rien à envoyer : il faut d'abord rendre la vidéo, vignette écrite.".into();
            return;
        };
        // Ce qui part est aussi ce qui reste écrit à côté de la vidéo.
        self.youtube.marquer();
        if let Some(e) = self.youtube.ecrire_si_besoin(true) {
            self.message = e;
        }
        match youtube::envoyer(&montee, &p.video, &self.youtube.description) {
            Ok(e) => {
                self.message = format!("Envoi de {}…", montee.file_name().unwrap_or_default().to_string_lossy());
                self.envoi = Some(e);
            }
            Err(e) => self.message = e,
        }
    }

    /// Lance VerdierCAM pour filmer : ses gestes vont où le Monteur les cherchera. Déjà ouvert, il n'est pas relancé
    /// (25/11/2026 : Christophe l'a souvent ouvert avec un travail dedans, qui repartait de zéro) : sa fenêtre est
    /// filmée telle quelle, et le message dit si ses gestes sont notés.
    fn filmer(&mut self) {
        let gestes = chemin_fiches().with_file_name("gestes");
        if self.capture.is_none() && self.filmer_verdiercam_ouvert(&gestes) {
            return;
        }
        let programme = noyau::systeme::verdiercam();
        if !programme.exists() {
            if std::env::var_os("MONTEUR_VERDIERCAM").is_some() {
                self.message = format!("VerdierCAM est introuvable : {}", programme.display());
            } else {
                // Il ne sera plus demandé : le choix est noté à côté des fiches.
                self.message = "VerdierCAM est introuvable : montre-moi où il est.".into();
                self.verdiercam_choisi = Some(Self::dialogue(noyau::systeme::maison(), "Où est VerdierCAM ?", FILTRE_VERDIERCAM));
            }
            return;
        }
        let _ = std::fs::create_dir_all(&gestes);
        let lance = noyau::systeme::commande(&programme)
            .env("VCAM_JOURNAL_VIDEO", &gestes)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn();
        self.message = match lance {
            Ok(_enfant) => {
                #[cfg(windows)]
                {
                    self.verdiercam_pid = Some(_enfant.id());
                }
                if self.capture.is_none() {
                    self.capture_prevue = Some(std::time::Instant::now() + DELAI_VERDIERCAM);
                    #[cfg(windows)]
                    {
                        capture::demander_sans_cadre();
                        self.verdiercam_lance = Some(std::time::Instant::now());
                    }
                }
                "VerdierCAM lancé, ses gestes sont notés. L'enregistrement commence dès que sa fenêtre s'ouvre.".into()
            }
            Err(e) => format!("VerdierCAM n'a pas pu être lancé : {e}"),
        };
    }

    /// Les caméras du poste, cherchées la première fois qu'on en a besoin.
    fn cameras(&mut self) -> &[webcam::Camera] {
        self.cameras.get_or_insert_with(webcam::cameras)
    }

    /// La webcam choisie se met à filmer avec la prise, dans le même dossier.
    fn lancer_webcam(&mut self, dossier: &Path) {
        self.webcam_bascules.clear();
        let Some(entree) = self.camera_choisie.clone() else { return };
        let camera = self.cameras().iter().find(|c| c.entree == entree).cloned().unwrap_or(webcam::Camera { nom: entree.clone(), entree });
        self.webcam = Some(webcam::Webcam::lancer(&camera, dossier));
    }

    /// La webcam en grand pendant qu'on filme, ou de retour en vignette : l'instant se note, et le montage de la prise
    /// en reçoit les passages (25/11/2026, la bascule proposée avec la webcam : « Oui, ajoute-la »).
    /// La fenêtre du Monteur est alors souvent cachée : une notification muette dit que l'appui est pris.
    fn basculer_webcam_en_direct(&mut self) {
        if self.webcam.is_none() {
            // La touche arrive bien, mais il n'y a rien à basculer : le dire, sinon elle semble ne pas marcher.
            notification::montrer(&format!("{TOUCHE_WEBCAM} reçue"), "La webcam n'est pas filmée en ce moment : coche Fichier › Filmer aussi la webcam, puis filme.");
            return;
        }
        let maintenant = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64());
        self.webcam_bascules.push(maintenant);
        if self.webcam_en_grand() {
            self.message = format!("Webcam en grand : {TOUCHE_WEBCAM} la ramène en vignette.");
            notification::montrer("Webcam en grand", &format!("{TOUCHE_WEBCAM} la ramène en vignette."));
        } else {
            self.message = "Webcam revenue en vignette.".into();
            notification::montrer("Webcam en vignette", "Le passage en grand est noté pour le montage.");
        }
    }

    /// Pendant la prise : la webcam est-elle en grand ?
    fn webcam_en_grand(&self) -> bool {
        self.webcam_bascules.len() % 2 == 1
    }

    /// Fichier › Filmer aussi la webcam : la caméra choisie (la première trouvée par défaut), ou plus de webcam.
    fn choisir_camera(&mut self, entree: Option<String>) {
        // Aucune caméra la dernière fois : peut-être branchée ou permise depuis, on cherche de nouveau.
        if self.cameras.as_ref().is_some_and(Vec::is_empty) {
            self.cameras = None;
        }
        match entree.or_else(|| self.cameras().first().map(|c| c.entree.clone())) {
            Some(e) => {
                let _ = std::fs::create_dir_all(noyau::systeme::donnees());
                let _ = std::fs::write(chemin_webcam(), &e);
                let nom = self.cameras().iter().find(|c| c.entree == e).map_or(e.clone(), |c| c.nom.clone());
                self.message = format!("La webcam ({nom}) sera filmée avec chaque prise.");
                self.camera_choisie = Some(e);
            }
            None => self.message = webcam::blocage().unwrap_or_else(|| "Aucune webcam trouvée sur ce poste.".into()),
        }
    }

    fn oublier_camera(&mut self) {
        let _ = std::fs::remove_file(chemin_webcam());
        self.camera_choisie = None;
        self.message = "La webcam ne sera plus filmée.".into();
    }

    /// VerdierCAM déjà ouvert : faux s'il ne l'est pas. Sa fenêtre est reprise comme quand le Monteur le lance.
    #[cfg(not(windows))]
    fn filmer_verdiercam_ouvert(&mut self, gestes: &Path) -> bool {
        let Some(ouvert) = noyau::systeme::verdiercam_ouvert(gestes) else { return false };
        self.filmer_fenetre_verdiercam();
        if self.capture.is_some() {
            let filme = std::mem::take(&mut self.message);
            self.message = format!("VerdierCAM est déjà ouvert. {filme} {}", self.demander_journal(ouvert.note, gestes, ouvert.pid));
        }
        true
    }

    /// LA FENÊTRE DE VERDIERCAM SANS RIEN DEMANDER (25/11/2026). Depuis le 23/11, le dialogue s'ouvrait à chaque prise,
    /// pour Filmer VerdierCAM aussi : Christophe commençait à parler, « et après, hop, il y a la boîte qui apparaît ». Le
    /// portail garde ici la fenêtre de VerdierCAM (`portail-verdiercam`) : choisie la toute première fois, reprise
    /// ensuite. Filmer, lui, demande toujours.
    ///
    /// DEUX ÉCRANS (07/12/2026, `docs/deux-ecrans.md`) : quand plusieurs sont branchés, chacun est filmé à part, sans
    /// la boîte, et la vidéo collée à l'arrêt suit la souris (la 3D à côté de VerdierCAM sur le deuxième écran).
    ///
    /// UN SEUL ÉCRAN, SANS LA BOÎTE (07/12/2026, idée 2), ET EN ENTIER (08/12/2026, idée 16 : « parfois je dois passer
    /// sous le navigateur […] Mais du coup, ça se voit pas ») : KWin dit sur quel écran est VerdierCAM, l'enregistreur
    /// filme cet écran entier par son nom, et KWin note pendant la prise où sont sa fenêtre et la souris. Sans réponse
    /// de KWin, le portail, comme avant.
    ///
    /// FENÊTRE SEULE (10/12/2026, `docs/chantiers/fenetre-ou-ecran.md`, Christophe : « si ça me filme tout l'écran, bah
    /// on va tout voir ») : choisie à côté du bouton, c'est le portail, un ou deux écrans : son bloc-notes posé
    /// par-dessus n'est pas filmé. Le choix se fait dans `capture::filmer_verdiercam`.
    #[cfg(not(windows))]
    fn filmer_fenetre_verdiercam(&mut self) {
        if self.capture.is_some() {
            return;
        }
        let dossier = self.dossier.chemin.clone();
        let cadrage = if self.fenetre_seule { capture::Cadrage::FenetreSeule } else { capture::Cadrage::EcranEntier };
        let premiere_fois = !chemin_jeton_verdiercam().exists();
        let gestes = chemin_fiches().with_file_name("gestes");
        // Plusieurs VerdierCAM : le suivi est celui dont le journal de gestes a été écrit en dernier (10/12/2026).
        #[cfg(target_os = "linux")]
        let ouverts = noyau::systeme::pids_verdiercam(&gestes);
        #[cfg(not(target_os = "linux"))]
        let ouverts: Vec<u32> = Vec::new();
        let suivi = noyau::systeme::verdiercam_suivi(&gestes, &ouverts);
        match capture::filmer_verdiercam(&dossier, cadrage, &chemin_jeton_verdiercam(), &ouverts, suivi, true) {
            Ok((mut c, filme)) => {
                // L'image figée alors qu'on travaille dans VerdierCAM se dit pendant la prise (10/12/2026).
                c.veiller_l_image(gestes);
                self.capture = Some(c);
                self.capture_simple = false;
                self.raccourci.get_or_insert_with(raccourci::lancer);
                self.lancer_webcam(&dossier);
                self.message = message_filmer_verdiercam(&filme, self.fenetre_seule, premiere_fois);
                // Le bouton du nanoKONTROL2 filme aussi, la fenêtre du Monteur cachée : lequel choisir, en notification.
                if matches!(filme, capture::Filme::Fenetre { choix: Some(_), .. }) {
                    notification::montrer("Quel VerdierCAM filmer", &self.message);
                }
            }
            Err(e) => self.message = e,
        }
    }

    /// Sous Windows, sa fenêtre est filmée sans rien demander, comme quand le Monteur le lance.
    #[cfg(windows)]
    fn filmer_verdiercam_ouvert(&mut self, gestes: &Path) -> bool {
        let Some(f) = capture::fenetre_du_programme(&nom_verdiercam()) else { return false };
        let pid = capture::processus(f.hwnd);
        let note = self.verdiercam_pid.is_some_and(|p| pid == Some(p));
        self.commencer_capture(&f, false);
        if self.capture.is_some() {
            self.message = format!("On filme VerdierCAM, déjà ouvert. {}", self.demander_journal(note, gestes, pid));
        }
        true
    }

    /// Le texte de la prise : un clic va à la phrase, « Couper » la retire du montage.
    fn panneau_texte(&mut self, ui: &Ui) {
        let Some(p) = &mut self.prise else {
            ui.text_colored(charte::c(charte::TEXT_2), "Choisir une prise à gauche.");
            return;
        };
        if p.montage.sous_titres.is_empty() {
            ui.text_wrapped("Pas encore de texte : Préparer le montage écoute la voix et l'écrit ici.");
            return;
        }
        // Le panneau est devant, avec du texte : ses sous-titres sont relus (la liste « Avant de rendre », idée 4).
        let fiche = self.fiches.fiches.entry(noyau::videos::cle(&p.video)).or_default();
        if !fiche.texte_relu {
            fiche.texte_relu = true;
            self.fiches_sales = true;
        }
        ui.set_next_item_width(-1.0);
        ui.input_text("##cherche", &mut self.cherche).hint("Chercher dans le texte…").build();
        let cherche = self.cherche.to_lowercase();
        let t = p.lecteur.position();
        let lecture = p.lecteur.en_lecture();
        let mut aller = None;
        let mut basculer = None;
        ui.child_window("phrases").build(ui, || {
            for (i, s) in p.montage.sous_titres.iter().enumerate() {
                if !cherche.is_empty() && !s.texte.to_lowercase().contains(&cherche) {
                    continue;
                }
                let coupee = p.montage.dans_une_coupe((s.debut + s.fin) / 2.0);
                let courante = s.debut <= t && t < s.fin;
                if courante && lecture && self.phrase_suivie != Some(i) {
                    self.phrase_suivie = Some(i);
                    ui.set_scroll_here_y(0.5);
                }
                let _id = ui.push_id(i as i32);
                if ui.small_button(if coupee { "Rétablir" } else { "Couper" }) {
                    basculer = Some(i);
                }
                ui.same_line();
                let couleur = if coupee { charte::TEXT_DISABLED } else if courante { charte::CHIFFRE_SAISIE } else { charte::TEXT };
                let _encre = ui.push_style_color(StyleColor::Text, charte::c(couleur));
                ui.text_wrapped(format!("{}  {}", etat::temps(s.debut), s.texte));
                if ui.is_item_hovered() {
                    ui.get_window_draw_list().add_rect(ui.item_rect_min(), ui.item_rect_max(), charte::vec(charte::ACCENT, 0.15)).filled(true).build();
                    if ui.is_mouse_clicked(MouseButton::Left) {
                        aller = Some(s.debut);
                    }
                }
            }
        });
        if let Some(a) = aller {
            p.lecteur.aller_a(a);
        }
        if let Some(i) = basculer {
            self.message = p.basculer_phrase(i);
        }
    }

    /// Lance l'enregistrement de l'écran, dans le dossier affiché.
    fn filmer_ecran(&mut self) {
        self.lancer_capture(false);
    }

    /// Une vidéo vite faite, pour montrer un bug : toujours dans Copies d'écran, sans décompte, et le
    /// projet ouvert n'en sait rien.
    fn filmer_simple(&mut self) {
        self.lancer_capture(true);
    }

    #[cfg(not(windows))]
    fn lancer_capture(&mut self, simple: bool) {
        // Le dialogue du portail s'ouvre à chaque fois (23/11/2026) : reprendre la fenêtre gardée sans rien demander
        // a fait filmer deux fois la mauvaise à Christophe. Filmer VerdierCAM seul garde la sienne.
        self.lancer_capture_portail(simple, None);
    }

    /// `jeton` : où le portail garde la fenêtre à reprendre ; `None`, le dialogue s'ouvre.
    #[cfg(not(windows))]
    fn lancer_capture_portail(&mut self, simple: bool, jeton: Option<&Path>) {
        if self.capture.is_some() {
            return;
        }
        let dossier = if simple { self.copies.clone() } else { self.dossier.chemin.clone() };
        match capture::Capture::lancer(&dossier, jeton, !simple) {
            Ok(c) => {
                self.capture = Some(c);
                self.capture_simple = simple;
                self.message = MESSAGE_CHOISIR_FENETRE.into();
                self.raccourci.get_or_insert_with(raccourci::lancer);
                if !simple {
                    self.lancer_webcam(&dossier);
                }
            }
            Err(e) => self.message = e,
        }
    }

    /// UN VERDIERCAM DÉJÀ OUVERT QUI NE NOTE PAS SES GESTES (07/12/2026, idée 1) : on lui demande de les noter
    /// (noyau::systeme::poser_demande_journal) ; suivre_capture attend sa réponse. Rend la fin du message.
    fn demander_journal(&mut self, note: bool, gestes: &Path, pid: Option<u32>) -> &'static str {
        if note {
            return gestes_notes(true);
        }
        match DemandeJournal::poser(gestes, pid) {
            Ok(d) => {
                self.demande_journal = Some(d);
                "On lui demande de noter ses gestes…"
            }
            Err(e) => {
                eprintln!("demande de journal : {e}");
                prevenir_gestes(false);
                gestes_notes(false)
            }
        }
    }

    /// La réponse de VerdierCAM à la demande de journal, pendant la prise.
    fn suivre_demande_journal(&mut self) {
        match self.demande_journal.as_mut().and_then(DemandeJournal::suivre) {
            None => {}
            Some(true) => {
                self.message = "VerdierCAM est déjà ouvert : on filme sa fenêtre. Gestes notés ✓".into();
                notification::montrer("Gestes de VerdierCAM notés ✓", "Zooms et étiquettes suivront tes gestes.");
            }
            Some(false) => {
                // Un VerdierCAM qui ne connaît pas la demande (déjà retirée) : on prévient comme avant.
                self.demande_journal = None;
                self.message = format!("VerdierCAM est déjà ouvert : on filme sa fenêtre. {}", gestes_notes(false));
                prevenir_gestes(false);
            }
        }
    }

    fn suivre_capture(&mut self) {
        while let Some(e) = self.raccourci.as_ref().and_then(|r| r.try_recv().ok()) {
            match e {
                raccourci::Evenement::Pret => eprintln!("raccourci global prêt"),
                raccourci::Evenement::Appui => self.capture.iter_mut().for_each(capture::Capture::arreter),
                raccourci::Evenement::Webcam => self.basculer_webcam_en_direct(),
                // Le bouton Arrêter reste là : un simple mot, sans gêner.
                raccourci::Evenement::Echec(e) => eprintln!("raccourci global indisponible : {e}"),
            }
        }
        if self.capture_prevue.is_some_and(|t| std::time::Instant::now() >= t) {
            self.capture_prevue = None;
            #[cfg(not(windows))]
            self.filmer_fenetre_verdiercam();
            #[cfg(windows)]
            self.attendre_verdiercam();
        }
        // LA BOÎTE DE CHOIX QUI NE VIENT PAS (27/11/2026). Sous Linux, c'est KDE qui la dessine, pas le Monteur : après
        // une mise à jour de Qt sans redémarrage, elle ne s'ouvrait plus, et Christophe restait devant « Choisis la
        // fenêtre à filmer » sans fenêtre. Au bout d'un moment, le message dit d'où ça vient et quoi faire. La veille
        // regarde la capture, pas le texte du message (10/12/2026) : Filmer VerdierCAM en fenêtre seule passe par le
        // portail avec un message à lui.
        #[cfg(not(windows))]
        if self.capture.as_mut().is_some_and(|c| c.boite_kde_en_retard(ATTENTE_BOITE_KDE)) {
            self.message = MESSAGE_BOITE_KDE.into();
        }
        // L'IMAGE FIGÉE PENDANT LA PRISE (10/12/2026, deuxième essai de Christophe : 75 et 221 s figées, rien ne l'a
        // dit). La fenêtre du Monteur est souvent cachée pendant qu'on filme : la notification muette le dit.
        #[cfg(not(windows))]
        if let Some(c) = self.capture.as_mut()
            && c.image_figee()
        {
            let message = quand_l_image_est_figee(c.par_le_portail(), &chemin_jeton_verdiercam());
            self.message = message.into();
            notification::montrer("La prise est figée", message);
        }
        if self.capture.is_some() {
            self.suivre_demande_journal();
        }
        let Some(fin) = self.capture.as_mut().and_then(capture::Capture::suivre) else { return };
        // La prise finie : VerdierCAM ferme le journal qu'on lui avait demandé.
        if let Some(d) = self.demande_journal.take() {
            d.finir();
        }
        let duree = self.capture.take().and_then(|c| c.duree).unwrap_or(0.0);
        let webcam = self.webcam.take().map(webcam::Webcam::finir);
        notification::retirer();
        let bascules = std::mem::take(&mut self.webcam_bascules);
        let note_webcam = match (&fin, webcam) {
            (capture::Fin::Prise(p, debut), Some(w)) if !self.capture_simple => {
                let en_grand: Vec<f64> = bascules.iter().map(|b| b - debut).collect();
                ranger_webcam(p, *debut, w, &noyau::montage::Webcam::passages_des_bascules(&en_grand, duree))
            }
            (_, Some(Ok((partiel, _)))) => {
                let _ = std::fs::remove_file(partiel);
                String::new()
            }
            _ => String::new(),
        };
        self.message = match fin {
            capture::Fin::Prise(p, _) if self.capture_simple => {
                if self.dossier.chemin == self.copies {
                    self.a_changer = Some(self.copies.clone());
                }
                format!("Vidéo enregistrée : {} ({}).", p.display(), chrono_court(duree))
            }
            capture::Fin::Prise(p, _) => {
                self.a_changer = Some(self.dossier.chemin.clone());
                let message = format!("Prise enregistrée : {} ({}). Préparation en cours.{note_webcam}", p.file_name().unwrap_or_default().to_string_lossy(), chrono_court(duree));
                self.a_ouvrir = Some(p.clone());
                self.a_preparer = Some(p);
                message
            }
            capture::Fin::Annulee => "Enregistrement annulé.".into(),
            capture::Fin::Erreur(e) => e,
        };
    }

    /// LA BOÎTE DU CHOIX À CHAQUE FOIS (23/11/2026). Filmer reprenait sans rien demander la fenêtre gardée, et pour
    /// en changer il fallait Fichier › Filmer une autre fenêtre : Christophe a filmé deux fois la mauvaise (« ça me
    /// prend la dernière fenêtre […] ce qui est complètement illogique »). La boîte s'ouvre donc toujours, la fenêtre
    /// gardée déjà choisie : la même fenêtre, c'est Entrée ; une autre, un clic.
    #[cfg(windows)]
    fn lancer_capture(&mut self, simple: bool) {
        if self.capture.is_some() || self.choix_fenetre.is_some() {
            return;
        }
        capture::demander_sans_cadre();
        self.choix_fenetre = Some(capture::ChoixFenetre::nouveau(simple, Some(&chemin_jeton_portail())));
        self.message = MESSAGE_CHOISIR_FENETRE.into();
    }

    #[cfg(windows)]
    fn commencer_capture(&mut self, fenetre: &capture::Fenetre, simple: bool) {
        let dossier = if simple { self.copies.clone() } else { self.dossier.chemin.clone() };
        match capture::lancer(&dossier, fenetre, !simple) {
            Ok(c) => {
                if !simple {
                    capture::garder(&chemin_jeton_portail(), fenetre);
                }
                self.capture = Some(c);
                self.capture_simple = simple;
                self.message = format!("On filme « {} ».", fenetre.titre);
                self.raccourci.get_or_insert_with(raccourci::lancer);
                if !simple {
                    self.lancer_webcam(&dossier);
                }
            }
            Err(e) => self.message = e,
        }
    }

    /// Filmer VerdierCAM sous Windows : sa fenêtre est filmée dès qu'elle s'ouvre, sans rien demander.
    #[cfg(windows)]
    fn attendre_verdiercam(&mut self) {
        match capture::fenetre_du_programme(&nom_verdiercam()) {
            Some(f) => {
                self.verdiercam_lance = None;
                self.commencer_capture(&f, false);
            }
            None if self.verdiercam_lance.is_none_or(|t| t.elapsed() > std::time::Duration::from_secs(40)) => {
                self.verdiercam_lance = None;
                self.message = "La fenêtre de VerdierCAM ne s'est pas ouverte : rien n'est filmé.".into();
            }
            None => self.capture_prevue = Some(std::time::Instant::now() + std::time::Duration::from_millis(500)),
        }
    }

    /// La boîte « Que filmer ? » (Windows) : les écrans entiers, puis les fenêtres ouvertes et leur programme.
    #[cfg(windows)]
    fn boite_fenetre(&mut self, ui: &Ui) {
        const TITRE: &str = "Que filmer ?";
        let Some(choix) = &mut self.choix_fenetre else { return };
        if !choix.ouverte {
            ui.open_popup(TITRE);
            choix.ouverte = true;
        }
        let mut filmer = None;
        if let Some(boite) = ui.begin_modal_popup_config(TITRE).flags(WindowFlags::ALWAYS_AUTO_RESIZE).begin() {
            ui.text_wrapped(if choix.simple {
                "Enregistrement simple : la vidéo va dans Copies d'écran, sans décompte."
            } else {
                "Tout l'écran pour plusieurs fenêtres, ou une seule. Celle filmée la dernière fois est déjà choisie : Entrée pour la reprendre, ou clique sur une autre."
            });
            ui.spacing();
            ui.child_window("fenetres").size([680.0, 320.0]).border(true).build(ui, || {
                for (i, f) in choix.fenetres.iter().enumerate() {
                    if ui.selectable_config(format!("{}   ·   {}##f{i}", f.titre, f.programme)).selected(choix.choisie == Some(i)).build() {
                        choix.choisie = Some(i);
                    }
                    if ui.is_item_hovered() && ui.is_mouse_double_clicked(MouseButton::Left) {
                        choix.choisie = Some(i);
                        filmer = Some(true);
                    }
                }
                if choix.fenetres.is_empty() {
                    ui.text_colored(charte::c(charte::TEXT_2), "Aucune fenêtre à filmer : ouvre-la, puis Actualiser.");
                }
            });
            let entree = ui.is_key_pressed(Key::Enter) || ui.is_key_pressed(Key::KeypadEnter);
            if (ui.button_with_size("Filmer##fenetre", [140.0, 30.0]) || entree) && choix.choisie.is_some() {
                filmer = Some(true);
            }
            ui.same_line();
            if ui.button_with_size("Actualiser", [120.0, 30.0]) {
                choix.rafraichir();
            }
            ui.same_line();
            if ui.button_with_size("Annuler##fenetre", [100.0, 30.0]) {
                filmer = Some(false);
            }
            if filmer.is_some() {
                ui.close_current_popup();
            }
            boite.end();
        }
        match filmer {
            Some(true) => {
                if let Some(c) = self.choix_fenetre.take()
                    && let Some(f) = c.choisie.and_then(|i| c.fenetres.get(i)).cloned()
                {
                    self.commencer_capture(&f, c.simple);
                }
            }
            Some(false) => {
                self.choix_fenetre = None;
                self.message = "Rien n'est filmé.".into();
            }
            None => {}
        }
    }

    /// Le dialogue de fichiers, en fond ; rend le fichier choisi, `None` à l'abandon.
    fn dialogue(depart: PathBuf, titre: &'static str, filtre: Filtre) -> Receiver<Option<PathBuf>> {
        let (envoi, recu) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = envoi.send(choisir_un_fichier(&depart, titre, filtre));
        });
        recu
    }

    /// Ouvre un fichier `.monteur` : la vidéo, à son chemin ou retrouvée à côté du fichier.
    fn ouvrir_fichier_projet(&mut self, chemin: PathBuf) {
        match noyau::projet::Projet::lire(&chemin) {
            Ok(projet) => match projet.retrouver_video(&chemin, &[self.copies.clone()]) {
                Some(video) => {
                    // Un projet rangé ailleurs, sous un autre nom : Ctrl+S y réécrit.
                    if chemin != noyau::chemin_derive(&video, noyau::EXTENSION_PROJET) {
                        self.fiches.fiches.entry(noyau::videos::cle(&video)).or_default().projet = chemin.to_string_lossy().into_owned();
                        self.fiches_sales = true;
                    }
                    if !etat::chemin_montage(&video).exists()
                        && let Some(mut m) = projet.montage()
                    {
                        let _ = m.ecrire(&etat::chemin_montage_a_ecrire(&video));
                    }
                    self.changer_de_dossier(video.parent().unwrap_or(&self.copies).to_path_buf());
                    self.a_ouvrir = Some(video);
                }
                None => self.message = format!("Sa vidéo est introuvable : {}", projet.video.display()),
            },
            Err(e) => self.message = e.0,
        }
    }

    /// Choisit une vidéo, la copie dans le projet et la pose à la tête.
    fn inserer_une_video(&mut self, par_dessus: bool) {
        let Some(p) = &self.prise else { return };
        if !p.dossier().starts_with(&self.racine) {
            self.message = "Une vidéo se range avec son projet : fais d'abord « Nouveau projet ».".into();
            return;
        }
        let (dossier, t) = (p.dossier().to_path_buf(), p.lecteur.position());
        let depart = noyau::systeme::videos_verdiercam();
        let (envoi, recu) = mpsc::channel();
        std::thread::spawn(move || {
            let choix = choisir_un_fichier(&depart, "Insérer une vidéo", FILTRE_VIDEOS);
            let _ = envoi.send(match choix {
                Some(chemin) => importer(&chemin, &dossier, par_dessus, t).map(Some),
                None => Ok(None),
            });
        });
        self.import = Some(recu);
        self.message = "Choisis la vidéo à insérer…".into();
    }

    fn ouvrir(&mut self, video: PathBuf) {
        if let Some(p) = &mut self.prise
            && let Some(e) = p.ecrire_si_besoin(true)
        {
            self.message = e;
        }
        self.prise = None;
        self.vue.oublier_source();
        match Prise::ouvrir(&video) {
            Ok(p) => {
                self.message = format!(
                    "{} : {} × {}, {} ; {} zoom(s), {} étiquette(s), {} sous-titre(s), {} coupe(s)",
                    video.file_name().unwrap_or_default().to_string_lossy(),
                    p.infos.largeur,
                    p.infos.hauteur,
                    temps(p.infos.duree),
                    p.montage.zooms.len(),
                    p.montage.etiquettes.len(),
                    p.montage.sous_titres.len(),
                    p.montage.coupes.len()
                );
                let fiche = self.fiches.fiches.entry(noyau::videos::cle(&video)).or_default().clone();
                self.vignette.charger(&video, &fiche, p.infos.duree);
                self.youtube.charger(&video);
                self.bande_neuve = true;
                self.prise = Some(p);
            }
            Err(e) => self.message = format!("{} ne s'ouvre pas : {e}", video.display()),
        }
    }

    /// Les touches, quand on n'écrit pas dans un champ.
    fn touches(&mut self, ui: &Ui) {
        if ui.io().want_text_input() {
            return;
        }
        let Some(p) = &mut self.prise else { return };
        if p.coupe_commencee.is_some() && (ui.is_key_pressed(Key::Enter) || ui.is_key_pressed(Key::KeypadEnter)) {
            let t = p.lecteur.position();
            self.message = p.marquer_coupe(t);
        }
        let (ctrl, maj) = (ui.io().key_ctrl(), ui.io().key_shift());
        let image = 1.0 / 30.0;
        let t = p.lecteur.position();
        if let Some(ic) = &mut p.intercalee {
            // Une vidéo intercalée passe : Espace la met en pause, Échap revient à la prise.
            if ui.is_key_pressed(Key::Space) {
                ic.lecteur.basculer();
            }
            if ui.is_key_pressed(Key::Escape) {
                p.sortir_de_l_intercalee();
            }
            return;
        }
        if ui.is_key_pressed(Key::Space) {
            p.lecteur.basculer();
        }
        if ui.is_key_pressed(Key::K) {
            p.lecteur.arreter();
        }
        if ui.is_key_pressed(Key::S) && !ctrl {
            self.message = p.scinder(t);
        }
        if ui.is_key_pressed(Key::M) && !ctrl {
            p.poser_chapitre(t);
            self.message = "Chapitre posé à la tête : donne-lui son titre dans l'inspecteur.".into();
        }
        if ui.is_key_pressed(Key::W) && !ctrl {
            self.message = p.basculer_webcam(t);
        }
        if ui.is_key_pressed(Key::R) && !ctrl {
            self.message = p.basculer_marque(t);
        }
        if ui.is_key_pressed(Key::Tab) && !ctrl
            && let Some(m) = p.aller_a_la_marque(maj)
        {
            self.message = m;
        }
        if ui.is_key_pressed(Key::Z) && !ctrl {
            p.nouveau_zoom(t);
            self.message = "Zoom posé : trace son cadre dans la visionneuse.".into();
        }
        if ui.is_key_pressed(Key::J) {
            p.lecteur.aller_a(t - 5.0);
        }
        if ui.is_key_pressed(Key::L) {
            p.lecteur.aller_a(t + 5.0);
        }
        if ui.is_key_pressed(Key::LeftArrow) {
            p.lecteur.aller_a(t - if maj { 1.0 } else { image });
        }
        if ui.is_key_pressed(Key::RightArrow) {
            p.lecteur.aller_a(t + if maj { 1.0 } else { image });
        }
        if ui.is_key_pressed(Key::Home) {
            p.lecteur.aller_a(0.0);
        }
        if ui.is_key_pressed(Key::End) {
            p.lecteur.aller_a(p.montage.duree);
        }
        if ui.is_key_pressed(Key::C) && !ctrl {
            self.message = p.marquer_coupe(t);
        }
        if ui.is_key_pressed(Key::Escape) {
            p.coupe_commencee = None;
            p.choix = None;
        }
        if ui.is_key_pressed(Key::Delete) {
            p.supprimer_choix();
        }
        if ctrl && ui.is_key_pressed(Key::Z) {
            if maj { p.refaire() } else { p.defaire() }
        }
        if ctrl && ui.is_key_pressed(Key::Y) {
            p.refaire();
        }
        if ctrl && ui.is_key_pressed(Key::S) {
            self.enregistrer_projet(maj);
        }
    }

    fn panneau_prises(&mut self, ui: &Ui, textures: &[Option<TextureId>]) {
        // Où l'on est : les prises d'OBS, ou un projet.
        let mut noms = vec!["Copies d'écran".to_string()];
        noms.extend(self.projets.iter().map(|p| p.file_name().unwrap_or_default().to_string_lossy().into_owned()));
        let mut rang = self.projets.iter().position(|p| *p == self.dossier.chemin).map_or(0, |i| i + 1);
        let largeur = ui.push_item_width(-1.0);
        if ui.combo_simple_string("##lieu", &mut rang, &noms) {
            let chemin = if rang == 0 { self.copies.clone() } else { self.projets[rang - 1].clone() };
            self.a_changer = Some(chemin);
        }
        drop(largeur);
        // Où c'est sur le disque : le projet est un dossier, on doit pouvoir le retrouver.
        // `~` ne dit rien sous Windows : le chemin entier.
        let maison = noyau::systeme::maison();
        let lieu = match self.dossier.chemin.strip_prefix(&maison) {
            Ok(r) if !cfg!(windows) => format!("~/{}", r.display()),
            _ => self.dossier.chemin.display().to_string(),
        };
        {
            let _gris = ui.push_style_color(StyleColor::Text, charte::c(charte::UNIT));
            ui.text_wrapped(&lieu);
        }
        if ui.small_button("Ouvrir le dossier") {
            self.ouvrir_le_dossier();
        }
        if self.dossier.chemin.starts_with(&self.racine) {
            ui.same_line();
            if ui.small_button("Fermer le projet") {
                self.fermer_projet();
            }
            if ui.is_item_hovered() {
                ui.tooltip_text("Tout est déjà enregistré. Retour à Copies d'écran : ce que tu filmes ensuite n'ira pas dans ce projet.");
            }
        }
        ui.spacing();
        let ouverte = self.prise.as_ref().map(|p| p.video.clone());
        const HAUT: f32 = 58.0;
        let (mh, ml) = (46.0, 46.0 * miniatures::LARGEUR as f32 / miniatures::HAUTEUR as f32);
        let liste = self.chemins_des_prises();
        let n = self.selection.nombre();
        if n > 1 {
            // Le choix multiple, en clair au-dessus de la liste : combien, et ce qu'on en fait.
            ui.text_colored(charte::c(charte::ACCENT), format!("{n} prises choisies"));
            ui.same_line();
            if ui.small_button("Corbeille…##choisies") {
                self.demander_corbeille(self.selection.choisies_dans(&liste));
            }
            ui.same_line();
            if ui.small_button("Aucune##choisies") {
                self.selection.vider();
            }
        }
        let (ctrl, maj) = (ui.io().key_ctrl(), ui.io().key_shift());
        let mut demande = None;
        let mut clic = None;
        for (i, (chemin, etat)) in self.dossier.prises.iter().enumerate() {
            let choisie = self.selection.est_choisie(chemin, ouverte.as_deref());
            if ui.selectable_config(format!("##prise{i}")).selected(choisie).size([0.0, HAUT]).build() {
                clic = Some(i);
            }
            if ui.is_item_clicked_with_button(MouseButton::Right) {
                demande = Some(self.selection.a_jeter(&liste, chemin));
            }
            if ui.is_item_hovered() {
                ui.tooltip_text("Ctrl+clic, Maj+clic : en choisir plusieurs. Clic droit : mettre à la corbeille");
            }
            let (a, b) = (ui.item_rect_min(), ui.item_rect_max());
            let dl = ui.get_window_draw_list();
            let (x, y) = (a[0] + 4.0, a[1] + (HAUT - mh) / 2.0);
            match textures.get(i).copied().flatten() {
                Some(t) => dl.add_image(t, [x, y], [x + ml, y + mh], [0.0, 0.0], [1.0, 1.0], [1.0, 1.0, 1.0, 1.0]),
                None => dl.add_rect([x, y], [x + ml, y + mh], charte::c(charte::BG_INPUT)).filled(true).build(),
            }
            let nom = chemin.file_stem().unwrap_or_default().to_string_lossy();
            let tx = x + ml + 8.0;
            dl.add_text([tx, a[1] + 8.0], charte::c(charte::TEXT), miniatures::nom_lisible(&nom));
            if let Some(d) = self.miniatures.duree(i) {
                dl.add_text([tx, a[1] + 31.0], charte::c(charte::UNIT), temps(d).split(',').next().unwrap_or(""));
            }
            // L'état à droite, en pastille, de la couleur de la maquette.
            let (fond, encre) = match *etat {
                "montée" => (charte::vec(charte::PISTE_ZOOM, 0.25), 0x8DB5FF),
                "vignette" => (charte::vec(charte::ALERTE, 0.2), 0xFFD54F),
                "envoyée" => (charte::vec(charte::SUCCES, 0.22), charte::SUCCES_TEXTE),
                _ => (charte::c(charte::BG_INPUT), charte::TEXT_2),
            };
            let l = ui.calc_text_size(etat)[0] + 14.0;
            let (px, py) = (b[0] - l - 6.0, a[1] + 30.0);
            dl.add_rect([px, py], [px + l, py + 19.0], fond).filled(true).rounding(9.0).build();
            dl.add_text([px + 7.0, py + 1.0], charte::c(encre), etat);
        }
        if self.dossier.prises.is_empty() {
            ui.text_wrapped(format!("Aucune vidéo dans {}", self.dossier.chemin.display()));
        }
        if let Some(i) = clic
            && self.selection.cliquer(&liste, i, ctrl, maj, ouverte.as_deref())
        {
            self.a_ouvrir = Some(liste[i].clone());
        }
        if let Some(d) = demande {
            self.demander_corbeille(d);
        }
    }

    fn chemins_des_prises(&self) -> Vec<PathBuf> {
        self.dossier.prises.iter().map(|(p, _)| p.clone()).collect()
    }

    /// Sous la barre de menus : ce qu'on fait le plus souvent, en vue.
    fn ruban(&mut self, ui: &Ui) {
        use outils::{Allure, Icone, filet, outil};
        let t = charte::TEXT;
        let pret = self.prise.as_ref().is_some_and(|p| p.preparation.is_none());
        if outil(ui, "##preparer", Icone::Preparer, "Préparer le montage", t, Allure::Primaire, "Zooms, étiquettes, sous-titres, temps morts : tout d'un coup.") && pret {
            self.lancer_la_preparation();
        }
        filet(ui);
        if outil(ui, "##rendre", Icone::Rendre, "Rendre", t, Allure::Simple, "Préréglages et file d'attente.") {
            self.fenetre_rendre = true;
        }
        ui.same_line();
        if outil(ui, "##voix", Icone::Voix, "Voix", charte::SUCCES, Allure::Simple, "Nettoyer la voix, écouter avant et après.") {
            self.voix.ouvrir();
        }
        filet(ui);
        if let Some(c) = &mut self.capture {
            let texte = match (c.temps(), c.decompte_restant()) {
                _ if c.en_finition() => "Finition du son…".to_string(),
                _ if c.en_arret() => "Arrêt en cours… (cliquer force)".to_string(),
                (_, Some(n)) => format!("Départ dans {n}"),
                (Some(t), _) => format!("Arrêter {}", chrono_court(t)),
                _ => "Annuler le choix".to_string(),
            };
            if outil(ui, "##arret_capture", Icone::Filmer, &texte, charte::ERREUR, Allure::EnCours, "") {
                c.arreter();
            }
            if let Some(db) = c.niveau().filter(|_| !c.en_finition()) {
                ui.same_line();
                vu_metre(ui, db, c.micro_muet());
            }
            // La webcam filmée avec la prise : verte dès sa première image, orange en grand. Un clic, Meta+F11 ou la
            // voie 5 du nanoKONTROL2 la passent en grand ou la ramènent.
            if let Some(w) = &self.webcam {
                ui.same_line();
                // À la hauteur de la barre du vu-mètre (30 px, la barre au milieu).
                let p = ui.cursor_pos();
                ui.set_cursor_pos([p[0], p[1] + 7.0]);
                let (couleur, texte) = match (w.tourne(), self.webcam_en_grand()) {
                    (_, true) => (charte::ACCENT, "● webcam en grand"),
                    (true, false) => (charte::SUCCES_TEXTE, "● webcam"),
                    (false, false) => (charte::TEXT_2, "○ webcam…"),
                };
                ui.text_colored(charte::c(couleur), texte);
                let clic = ui.is_item_clicked();
                if ui.is_item_hovered() {
                    ui.tooltip_text(format!("{} : filmée à part, incrustée au montage. Un clic ou {} la passe en grand, puis la ramène.", w.camera.nom, TOUCHE_WEBCAM));
                }
                if clic {
                    self.basculer_webcam_en_direct();
                }
            }
        } else {
            // UN SEUL BOUTON (07/12/2026, idée 3) : il filme VerdierCAM, et la ligne à côté dit comment. Une autre
            // fenêtre ou tout l'écran : Fichier › Filmer une autre fenêtre ou tout l'écran.
            self.suivre_devine();
            if outil(ui, "##filmer", Icone::Filmer, "Filmer", charte::ERREUR, Allure::Simple, "Filme VerdierCAM : lancé s'il n'est pas ouvert, tel quel s'il l'est. Ses gestes sont notés pour préparer le montage. Une autre fenêtre : menu Fichier.") {
                self.filmer();
            }
            // FENÊTRE SEULE OU ÉCRAN ENTIER (10/12/2026, `docs/chantiers/fenetre-ou-ecran.md`) : l'un sous l'autre, à la
            // hauteur du bouton. Pas sous Windows : la fenêtre y est toujours filmée seule.
            #[cfg(not(windows))]
            {
                ui.same_line();
                self.choix_cadrage(ui);
            }
            if let Some((_, d)) = &self.devine {
                ui.same_line();
                let p = ui.cursor_pos();
                ui.set_cursor_pos([p[0], p[1] + 7.0]);
                ui.text_colored(charte::c(charte::TEXT_2), ligne_filmer(*d, self.fenetre_seule));
            }
        }
        let Some(p) = &mut self.prise else { return };
        filet(ui);
        if outil(ui, "##annuler", Icone::Annuler, "Annuler", t, Allure::Simple, "Ctrl+Z") {
            p.defaire();
        }
        ui.same_line();
        if outil(ui, "##retablir", Icone::Retablir, "Rétablir", t, Allure::Simple, "Ctrl+Maj+Z") {
            p.refaire();
        }
    }

    /// Les deux choix à côté de Filmer : « Fenêtre seule », « Écran entier ». Le choix est gardé pour les prises
    /// suivantes ; la ligne le dit tout de suite.
    #[cfg(not(windows))]
    fn choix_cadrage(&mut self, ui: &Ui) {
        let _serre = ui.push_style_var(StyleVar::ItemSpacing([8.0, 2.0]));
        let _petit = ui.push_style_var(StyleVar::FramePadding([2.0, 2.0]));
        let mut choisi = None;
        ui.group(|| {
            if ui.radio_button_bool("Fenêtre seule", self.fenetre_seule) {
                choisi = Some(true);
            }
            if ui.is_item_hovered() {
                ui.tooltip_text("Seulement la fenêtre de VerdierCAM : ce que tu poses par-dessus (ton bloc-notes) n'est pas filmé.");
            }
            if ui.radio_button_bool("Écran entier", !self.fenetre_seule) {
                choisi = Some(false);
            }
            if ui.is_item_hovered() {
                ui.tooltip_text("Tout l'écran où est VerdierCAM : le navigateur passé devant se voit, les notifications aussi.");
            }
        });
        if let Some(seule) = choisi {
            self.choisir_cadrage(seule);
        }
    }

    /// Fenêtre seule (`true`) ou écran entier, gardé pour les prises suivantes.
    #[cfg(not(windows))]
    fn choisir_cadrage(&mut self, seule: bool) {
        let cadrage = if seule { capture::Cadrage::FenetreSeule } else { capture::Cadrage::EcranEntier };
        self.fenetre_seule = seule;
        self.message = match capture::garder_cadrage(&capture::chemin_fenetre_seule(), cadrage) {
            Err(e) => format!("Le choix vaut pour cette fois, il ne s'écrit pas : {e}"),
            Ok(()) if seule => "Filmer : la fenêtre de VerdierCAM seule. Ce que tu poses par-dessus ne sera pas dans la vidéo.".into(),
            Ok(()) => "Filmer : l'écran entier de VerdierCAM. Le navigateur passé devant se verra, les notifications aussi.".into(),
        };
    }

    /// La ligne à côté de Filmer, devinée en fond toutes les 2 s.
    fn suivre_devine(&mut self) {
        if let Some(r) = &self.devine_recu
            && let Ok(d) = r.try_recv()
        {
            self.devine = Some((std::time::Instant::now(), d));
            self.devine_recu = None;
        }
        let vieille = self.devine.as_ref().is_none_or(|(quand, _)| quand.elapsed().as_secs_f64() >= 2.0);
        if vieille && self.devine_recu.is_none() {
            let (envoi, recu) = mpsc::channel();
            let gestes = chemin_fiches().with_file_name("gestes");
            std::thread::spawn(move || {
                let _ = envoi.send(deviner_filmer(&gestes));
            });
            self.devine_recu = Some(recu);
        }
    }

    /// Les gestes de montage, au-dessus de la ligne de temps : là où on les fait.
    fn barre_montage(&mut self, ui: &Ui) {
        use outils::{Allure, Icone, filet, outil};
        let c = charte::TEXT;
        let Some(p) = &mut self.prise else { return };
        let t = p.lecteur.position();
        let en_cours = p.coupe_commencee.is_some();
        let (icone, nom, allure) = if en_cours { (Icone::Valider, "Valider la coupe", Allure::EnCours) } else { (Icone::Couper, "Couper (C)", Allure::Simple) };
        if outil(ui, "##couper", icone, nom, c, allure, "Une première fois au début du passage, puis clic droit, Entrée ou C à sa fin. Échap abandonne.") {
            self.message = p.marquer_coupe(t);
        }
        ui.same_line();
        if outil(ui, "##scinder", Icone::Scinder, "Scinder (S)", c, Allure::Simple, "Coupe en deux l'élément choisi, à la tête de lecture.") {
            self.message = p.scinder(t);
        }
        ui.same_line();
        if outil(ui, "##avant", Icone::CouperAvant, "Couper avant", c, Allure::Simple, "Retire tout ce qui précède la tête de lecture.") {
            p.ajouter_coupe(0.0, t);
        }
        ui.same_line();
        if outil(ui, "##apres", Icone::CouperApres, "Couper après", c, Allure::Simple, "Retire tout ce qui suit la tête de lecture.") {
            p.ajouter_coupe(t, p.montage.duree);
        }
        filet(ui);
        if outil(ui, "##zoom", Icone::Zoom, "Zoom (Z)", charte::PISTE_ZOOM, Allure::Simple, "Un zoom à la tête de lecture : trace son cadre dans la visionneuse.") {
            p.nouveau_zoom(t);
            self.message = "Zoom posé : trace son cadre dans la visionneuse.".into();
        }
        ui.same_line();
        if outil(ui, "##chapitre", Icone::Chapitre, "Chapitre (M)", charte::MARQUEUR, Allure::Simple, "Un chapitre à la tête de lecture.") {
            p.poser_chapitre(t);
            self.message = "Chapitre posé à la tête : donne-lui son titre dans l'inspecteur.".into();
        }
        filet(ui);
        if outil(ui, "##intercaler", Icone::Intercaler, "Intercaler", c, Allure::Simple, "À la tête de lecture : la prise s'arrête, la vidéo passe avec son son, la prise reprend.") {
            self.inserer_une_video(false);
        }
        ui.same_line();
        if outil(ui, "##dessus", Icone::Dessus, "Par-dessus", c, Allure::Simple, "À la tête de lecture : la vidéo remplace l'image, ta voix continue.") {
            self.inserer_une_video(true);
        }
    }

    /// Une ou plusieurs prises à jeter : la confirmation s'ouvre au prochain tour.
    fn demander_corbeille(&mut self, videos: Vec<PathBuf>) {
        if videos.is_empty() {
            return;
        }
        self.a_jeter = videos;
        self.ouvrir_corbeille = true;
    }

    /// La confirmation : combien de prises, lesquelles, et tout ce qui part avec elles.
    fn boite_corbeille(&mut self, ui: &Ui) {
        const TITRE: &str = "Mettre à la corbeille";
        if std::mem::take(&mut self.ouvrir_corbeille) {
            ui.open_popup(TITRE);
        }
        let Some(boite) = ui.begin_modal_popup_config(TITRE).flags(WindowFlags::ALWAYS_AUTO_RESIZE).begin() else { return };
        if self.a_jeter.is_empty() {
            ui.close_current_popup();
            boite.end();
            return;
        }
        let videos = self.a_jeter.clone();
        let taille = |fichiers: &[PathBuf]| -> u64 { fichiers.iter().filter_map(|f| std::fs::metadata(f).ok()).map(|m| m.len()).sum() };
        let nom = |v: &Path| v.file_name().unwrap_or_default().to_string_lossy().into_owned();
        if let [video] = videos.as_slice() {
            let fichiers = noyau::videos::fichiers_lies(video);
            ui.text(nom(video));
            ui.text_colored(charte::c(charte::TEXT_2), format!("{} fichier(s), {:.0} Mo :", fichiers.len(), taille(&fichiers) as f64 / 1e6));
            for f in &fichiers {
                ui.bullet_text(f.file_name().unwrap_or_default().to_string_lossy());
            }
        } else {
            // Plusieurs : une ligne par prise, ses fichiers et son poids ; la liste défile si elle est longue.
            let parts: Vec<(String, usize, u64)> = videos
                .iter()
                .map(|v| {
                    let f = noyau::videos::fichiers_lies(v);
                    (nom(v), f.len(), taille(&f))
                })
                .collect();
            let (nf, octets) = parts.iter().fold((0, 0), |(n, o), p| (n + p.1, o + p.2));
            ui.text(format!("{} prises", videos.len()));
            ui.text_colored(charte::c(charte::TEXT_2), format!("{nf} fichier(s), {:.0} Mo en tout :", octets as f64 / 1e6));
            let haut = (parts.len() as f32 * ui.text_line_height_with_spacing()).min(260.0);
            ui.child_window("##prises_a_jeter").size([520.0, haut]).build(ui, || {
                for (n, k, o) in &parts {
                    ui.bullet_text(format!("{n}  ({k} fichier(s), {:.0} Mo)", *o as f64 / 1e6));
                }
            });
        }
        ui.spacing();
        ui.text_wrapped("Tu pourras les récupérer depuis la corbeille.");
        if let Some(p) = self.prise.as_ref().filter(|p| videos.contains(&p.video)) {
            let dit = if videos.len() > 1 { format!("La prise ouverte en fait partie ({}) : elle est enregistrée, puis fermée.", nom(&p.video)) } else { "C'est la prise ouverte : elle est enregistrée, puis fermée.".to_string() };
            ui.text_colored(charte::c(charte::ALERTE), dit);
        }
        let envoyees = videos.iter().filter(|v| !self.fiches.fiches.get(&noyau::videos::cle(v)).map_or("", |f| f.youtube_id.as_str()).is_empty()).count();
        match (envoyees, videos.len()) {
            (0, _) => {}
            (_, 1) => ui.text_colored(charte::c(charte::ALERTE), "Cette vidéo a été envoyée : elle reste sur YouTube."),
            (1, _) => ui.text_colored(charte::c(charte::ALERTE), "L'une d'elles a été envoyée : elle reste sur YouTube."),
            (k, _) => ui.text_colored(charte::c(charte::ALERTE), format!("{k} d'entre elles ont été envoyées : elles restent sur YouTube.")),
        }
        ui.spacing();
        let bouton = if videos.len() > 1 { format!("Mettre les {} à la corbeille", videos.len()) } else { "Mettre à la corbeille".to_string() };
        if ui.button_with_size(&bouton, [220.0, 30.0]) {
            self.a_jeter.clear();
            self.mettre_a_la_corbeille(&videos);
            ui.close_current_popup();
        }
        ui.same_line();
        if ui.button_with_size("Annuler##corbeille", [100.0, 30.0]) {
            self.a_jeter.clear();
            ui.close_current_popup();
        }
        boite.end();
    }

    /// Jamais de suppression définitive : la corbeille du système (crate `trash`), récupérable. Toutes
    /// les prises d'un seul appel ; la prise ouverte, si elle en est, est enregistrée et fermée avant.
    fn mettre_a_la_corbeille(&mut self, videos: &[PathBuf]) {
        if videos.is_empty() {
            return;
        }
        if self.rendu.is_some() || self.envoi.is_some() {
            self.message = "Un rendu ou un envoi est en cours : attends sa fin.".into();
            return;
        }
        if self.prise.as_ref().is_some_and(|p| videos.contains(&p.video)) {
            if let Some(e) = self.prise.as_mut().and_then(|p| p.ecrire_si_besoin(true)) {
                self.message = e;
                return;
            }
            // Le verrou et le fichier ouvert partent avec la prise.
            self.prise = None;
            self.vue.oublier_source();
        }
        let mut fichiers: Vec<PathBuf> = videos.iter().flat_map(|v| noyau::videos::fichiers_lies(v)).collect();
        fichiers.sort();
        fichiers.dedup();
        let sortie = trash::delete_all(&fichiers);
        self.selection.vider();
        self.a_changer = Some(self.dossier.chemin.clone());
        self.message = match (sortie, videos) {
            (Ok(()), [video]) => format!("{} fichier(s) à la corbeille : {}.", fichiers.len(), video.file_name().unwrap_or_default().to_string_lossy()),
            (Ok(()), _) => format!("{} prises à la corbeille, {} fichier(s).", videos.len(), fichiers.len()),
            (Err(e), _) => format!("Corbeille impossible : {e}"),
        };
    }

    /// « Télécharger le modèle des sous-titres » : ce qui part, d'où, où ça se range.
    fn boite_modele(&mut self, ui: &Ui) {
        const TITRE: &str = "Modèle des sous-titres";
        if std::mem::take(&mut self.ouvrir_modele) {
            ui.open_popup(TITRE);
        }
        let Some(boite) = ui.begin_modal_popup_config(TITRE).flags(WindowFlags::ALWAYS_AUTO_RESIZE).begin() else { return };
        let dossier = noyau::sous_titres::modeles_du_monteur();
        let total: u64 = noyau::sous_titres::A_TELECHARGER.iter().map(|f| f.taille).sum();
        ui.text_wrapped(format!(
            "Whisper large-v3-turbo et la détection de voix : {:.0} Mo depuis huggingface.co, rangés dans {}. Les sous-titres se font ensuite sur ce poste, rien n'est envoyé.",
            total as f64 / 1e6,
            dossier.display()
        ));
        if let Some(m) = noyau::sous_titres::trouver_modele() {
            ui.text_colored(charte::c(charte::SUCCES_TEXTE), format!("Un modèle est déjà là : {}", m.display()));
        }
        if noyau::systeme::trouver_programme("whisper-cli").is_none() {
            ui.text_colored(charte::c(charte::ALERTE), "whisper-cli est introuvable : sans lui, le modèle ne servira pas.");
        }
        ui.spacing();
        if ui.button_with_size("Télécharger", [160.0, 30.0]) {
            self.telechargement = Some(telechargement::Telechargement::lancer(&noyau::sous_titres::A_TELECHARGER, dossier));
            self.message = "Modèle des sous-titres : téléchargement…".into();
            ui.close_current_popup();
        }
        ui.same_line();
        if ui.button_with_size("Annuler##modele", [100.0, 30.0]) {
            ui.close_current_popup();
        }
        boite.end();
    }

    /// « Quitter quand même ? », quand on ferme pendant le téléchargement du modèle.
    fn boite_quitter(&mut self, ui: &Ui) {
        const TITRE: &str = "Quitter le Monteur ?";
        if std::mem::take(&mut self.ouvrir_quitter) {
            ui.open_popup(TITRE);
        }
        let Some(boite) = ui.begin_modal_popup_config(TITRE).flags(WindowFlags::ALWAYS_AUTO_RESIZE).begin() else { return };
        let avance = self.telechargement.as_ref().map_or(1.0, telechargement::Telechargement::avance);
        ui.text(format!("Le modèle des sous-titres est en cours de téléchargement ({:.0} %).", avance * 100.0));
        ui.text("En quittant, il s'arrête ; le prochain téléchargement reprendra où il en est.");
        ui.spacing();
        if ui.button_with_size("Continuer le téléchargement", [230.0, 30.0]) {
            ui.close_current_popup();
        }
        ui.same_line();
        if ui.button_with_size("Quitter quand même", [170.0, 30.0]) {
            self.quitter = true;
            ui.close_current_popup();
        }
        boite.end();
    }

    fn suivre_telechargement(&mut self) {
        let Some(fin) = self.telechargement.as_mut().and_then(telechargement::Telechargement::suivre) else { return };
        self.telechargement = None;
        self.message = match fin {
            Ok(()) => "Modèle des sous-titres prêt : Préparer fera les sous-titres.".into(),
            Err(e) => format!("Modèle des sous-titres : {e}"),
        };
    }

    fn boite_projet(&mut self, ui: &Ui) {
        if std::mem::take(&mut self.ouvrir_boite) {
            ui.open_popup("Nouveau projet");
        }
        if let Some(boite) = ui.begin_modal_popup("Nouveau projet") {
            ui.text_wrapped("Un projet est un dossier : la vidéo, sa vignette, son montage et ses rendus y sont rangés ensemble.");
            ui.spacing();
            ui.text("Le nom du projet :");
            let l = ui.push_item_width(380.0);
            let entree = ui.input_text("##nom", &mut self.nom_projet).enter_returns_true(true).build();
            drop(l);
            let part = self.prise.as_ref().is_some_and(|p| !p.dossier().starts_with(&self.racine));
            ui.text_colored(
                charte::c(charte::UNIT),
                if part { format!("La prise et tout ce qui l'accompagne partent dans {}/", self.racine.display()) } else { format!("Un dossier vide dans {}/", self.racine.display()) },
            );
            let valide = noyau::projets::nom_de_projet(&self.nom_projet).is_some();
            if (ui.button_with_size("Créer le projet", [180.0, 30.0]) || entree) && valide {
                let nom = self.nom_projet.clone();
                ui.close_current_popup();
                self.nouveau_projet(&nom);
            }
            ui.same_line();
            if ui.button_with_size("Annuler##projet", [100.0, 30.0]) {
                ui.close_current_popup();
            }
            boite.end();
        }
        if std::mem::take(&mut self.ouvrir_boite_ranger) {
            ui.open_popup("Ranger cette vidéo");
        }
        if let Some(boite) = ui.begin_modal_popup("Ranger cette vidéo") {
            let (nom, plan) = self.rangement_propose.clone().unwrap_or_default();
            let destination = self.racine.join(&nom);
            ui.text(format!("{} fichier(s) → Projets › {nom}", plan.len()));
            ui.spacing();
            ui.child_window("##plan").size([560.0, 220.0]).border(true).build(ui, || {
                for (_, cible) in &plan {
                    let relatif = cible.strip_prefix(&destination).unwrap_or(cible);
                    ui.text(relatif.to_string_lossy());
                }
            });
            ui.text_colored(charte::c(charte::UNIT), "Rien n'est écrasé ni effacé. Fichier › Remettre dans Copies d'écran la remet comme avant.");
            ui.spacing();
            if ui.button_with_size("Ranger##ranger", [180.0, 30.0]) {
                ui.close_current_popup();
                self.rangement_propose = None;
                self.ranger_d_office(false);
            }
            ui.same_line();
            if ui.button_with_size("Annuler##ranger", [100.0, 30.0]) {
                ui.close_current_popup();
                self.rangement_propose = None;
            }
            boite.end();
        }
        if std::mem::take(&mut self.ouvrir_boite_nom) {
            ui.open_popup("Renommer le dossier");
        }
        if let Some(boite) = ui.begin_modal_popup("Renommer le dossier") {
            let (ancien, nom) = self.nom_a_proposer.as_ref().map_or((String::new(), String::new()), |(d, n)| (d.file_name().unwrap_or_default().to_string_lossy().into_owned(), n.clone()));
            ui.text(format!("Le titre est écrit : renommer le dossier « {ancien} »"));
            ui.text(format!("en « {nom} » ?"));
            ui.text_colored(charte::c(charte::UNIT), "Tout ce qu'il tient le suit. Demandé une seule fois.");
            ui.spacing();
            if ui.button_with_size("Renommer##nom", [180.0, 30.0]) {
                ui.close_current_popup();
                self.renommer_le_projet();
            }
            ui.same_line();
            if ui.button_with_size("Garder ce nom##nom", [180.0, 30.0]) {
                ui.close_current_popup();
                if let Some((dossier, _)) = self.nom_a_proposer.take()
                    && let Err(e) = noyau::projets::garder_le_nom(&dossier)
                {
                    self.message = e.0;
                }
            }
            boite.end();
        }
    }

    fn panneau_visionneuse(&mut self, ui: &Ui, image: Option<TextureId>) {
        let dispo = ui.content_region_avail();
        self.vue.taille = [dispo[0].max(64.0) as u32, (dispo[1] - 44.0).max(36.0) as u32];
        let Some(p) = &mut self.prise else {
            ui.text_colored(charte::c(charte::TEXT_2), "Choisir une prise à gauche.");
            return;
        };
        if let (Some(id), Some(taille)) = (image, self.vue.taille_image()) {
            let x0 = ui.cursor_pos()[0] + (dispo[0] - taille[0]).max(0.0) / 2.0;
            ui.set_cursor_pos([x0, ui.cursor_pos()[1]]);
            let coin = ui.cursor_screen_pos();
            ui.image(id, taille);
            // Un zoom choisi, à l'arrêt : l'image entière et son cadre orange. Glisser dedans le
            // déplace ; un coin le retaille ; tracer à côté en fait un autre ; la molette grossit.
            if let Some(Choix { sorte: Sorte::Zoom, indice }) = p.choix
                && !p.lecteur.en_lecture()
                && let Some(z) = p.montage.zooms.get(indice).cloned()
            {
                let [x, y, l, h] = noyau::analyse::cadre_zoom(z.facteur, z.cx, z.cy);
                let a = [coin[0] + x as f32 * taille[0], coin[1] + y as f32 * taille[1]];
                let b = [a[0] + l as f32 * taille[0], a[1] + h as f32 * taille[1]];
                let dl = ui.get_window_draw_list();
                dl.add_rect(a, b, charte::c(charte::ACCENT)).thickness(3.0).build();
                let coins = [[a[0], a[1]], [b[0], a[1]], [a[0], b[1]], [b[0], b[1]]];
                for c in coins {
                    dl.add_rect([c[0] - 5.0, c[1] - 5.0], [c[0] + 5.0, c[1] + 5.0], charte::c(charte::ACCENT)).filled(true).build();
                }
                let souris = ui.io().mouse_pos();
                let (fx, fy) = (((souris[0] - coin[0]) / taille[0]) as f64, ((souris[1] - coin[1]) / taille[1]) as f64);
                let (fx, fy) = (fx.clamp(0.0, 1.0), fy.clamp(0.0, 1.0));
                let proche = coins.iter().position(|c| (c[0] - souris[0]).abs() <= 10.0 && (c[1] - souris[1]).abs() <= 10.0);
                if ui.is_item_hovered() {
                    // Haut gauche et bas droit : « \\ » ; haut droit et bas gauche : « / ».
                    match proche {
                        Some(0 | 3) => ui.set_mouse_cursor(Some(MouseCursor::ResizeNWSE)),
                        Some(_) => ui.set_mouse_cursor(Some(MouseCursor::ResizeNESW)),
                        None => {}
                    }
                    if ui.is_mouse_clicked(MouseButton::Left) {
                        p.retenir();
                        let dedans = souris[0] >= a[0] && souris[0] <= b[0] && souris[1] >= a[1] && souris[1] <= b[1];
                        self.cadre_saisi = Some(match proche {
                            // Le coin opposé reste en place.
                            Some(i) => {
                                let o = coins[3 - i];
                                Saisie::Tracer(((o[0] - coin[0]) / taille[0]) as f64, ((o[1] - coin[1]) / taille[1]) as f64)
                            }
                            None if dedans => Saisie::Deplacer(souris, x + l / 2.0, y + h / 2.0),
                            None => Saisie::Tracer(fx, fy),
                        });
                    }
                    let m = ui.io().mouse_wheel();
                    if m != 0.0 {
                        p.retenir();
                        let f = (z.facteur * if m > 0.0 { 1.08 } else { 1.0 / 1.08 }).clamp(noyau::montage::FACTEUR_MIN, noyau::montage::FACTEUR_MAX);
                        if let Some(zz) = p.montage.zooms.get_mut(indice) {
                            zz.facteur = noyau::arrondi::arrondi(f, 2);
                        }
                        p.modifie();
                    }
                }
                if !ui.is_mouse_down(MouseButton::Left) {
                    self.cadre_saisi = None;
                }
                if let (Some(saisie), Some(zz)) = (self.cadre_saisi, p.montage.zooms.get_mut(indice)) {
                    match saisie {
                        Saisie::Deplacer(depart, cx0, cy0) => {
                            zz.cx = etat::centre_borne(cx0 + ((souris[0] - depart[0]) / taille[0]) as f64, zz.facteur);
                            zz.cy = etat::centre_borne(cy0 + ((souris[1] - depart[1]) / taille[1]) as f64, zz.facteur);
                        }
                        Saisie::Tracer(ax, ay) => (zz.facteur, zz.cx, zz.cy) = etat::zoom_trace(ax, ay, fx, fy),
                    }
                    p.modifie();
                }
            } else if !p.lecteur.en_lecture()
                && let Some(camera) = self.vue.taille_camera()
                && let Some(w) = p.montage.webcam.clone().filter(|w| w.montrer && w.grandeur(p.lecteur.position()) == 0.0)
            {
                // LA WEBCAM À LA SOURIS, à l'arrêt et en vignette : glisser dedans la déplace, son coin bas droit la
                // retaille. La place se garde en fractions de l'image, la taille en fraction de sa largeur.
                let cible = composeur::dessin::R::new(coin[0] as f64, coin[1] as f64, taille[0] as f64, taille[1] as f64);
                let r = composeur::dessin::rect_webcam(&w, p.lecteur.position(), cible, camera);
                let (a, b) = ([r.x as f32, r.y as f32], [(r.x + r.l) as f32, (r.y + r.h) as f32]);
                let souris = ui.io().mouse_pos();
                let dessus = souris[0] >= a[0] && souris[0] <= b[0] && souris[1] >= a[1] && souris[1] <= b[1];
                let poignee = (souris[0] - b[0]).abs() <= 10.0 && (souris[1] - b[1]).abs() <= 10.0;
                if ui.is_item_hovered() && (dessus || poignee) || self.webcam_saisie.is_some() {
                    let dl = ui.get_window_draw_list();
                    dl.add_rect(a, b, charte::c(charte::ACCENT)).thickness(2.0).build();
                    dl.add_rect([b[0] - 6.0, b[1] - 6.0], [b[0] + 6.0, b[1] + 6.0], charte::c(charte::ACCENT)).filled(true).build();
                    if poignee || matches!(self.webcam_saisie, Some(SaisieWebcam::Retailler(..))) {
                        ui.set_mouse_cursor(Some(MouseCursor::ResizeNWSE));
                    } else {
                        ui.set_mouse_cursor(Some(MouseCursor::ResizeAll));
                    }
                    if ui.is_item_hovered() && ui.is_mouse_clicked(MouseButton::Left) {
                        p.retenir();
                        self.webcam_saisie = Some(if poignee { SaisieWebcam::Retailler(souris, w.largeur) } else { SaisieWebcam::Deplacer(souris, w.x, w.y) });
                    }
                }
                if !ui.is_mouse_down(MouseButton::Left) {
                    self.webcam_saisie = None;
                }
                if let (Some(saisie), Some(ww)) = (self.webcam_saisie, p.montage.webcam.as_mut()) {
                    let arrondi = |v: f64| noyau::arrondi::arrondi(v, 3);
                    match saisie {
                        SaisieWebcam::Deplacer(depart, x0, y0) => {
                            let (fl, fh) = (r.l / cible.l, r.h / cible.h);
                            ww.x = arrondi((x0 + ((souris[0] - depart[0]) / taille[0]) as f64).clamp(0.0, 1.0 - fl));
                            ww.y = arrondi((y0 + ((souris[1] - depart[1]) / taille[1]) as f64).clamp(0.0, 1.0 - fh));
                        }
                        SaisieWebcam::Retailler(depart, l0) => {
                            let l = l0 + ((souris[0] - depart[0]) / taille[0]) as f64;
                            ww.largeur = arrondi(l.clamp(noyau::montage::WEBCAM_MIN, noyau::montage::WEBCAM_MAX));
                        }
                    }
                    p.modifie();
                }
            }
        }
        // Le transport.
        let t = p.lecteur.position();
        {
            let _f = self.mono.map(|f| ui.push_font(f));
            ui.text_colored(charte::c(charte::CHIFFRE_SAISIE), temps(t));
            ui.same_line();
            ui.text_colored(charte::c(charte::UNIT), format!("/ {}", temps(p.montage.duree)));
        }
        ui.same_line();
        ui.dummy([10.0, 1.0]);
        ui.same_line();
        if bouton_forme(ui, "debut", Forme::Debut, false, "Au début") {
            p.lecteur.aller_a(0.0);
        }
        ui.same_line();
        if bouton_forme(ui, "reculer", Forme::Reculer, false, "5 s en arrière (J)") {
            p.lecteur.aller_a(t - 5.0);
        }
        ui.same_line();
        let en_lecture = p.lecteur.en_lecture();
        let forme = if en_lecture { Forme::Pause } else { Forme::Lire };
        if bouton_forme(ui, "lire", forme, true, if en_lecture { "Pause (Espace)" } else { "Lire (Espace)" }) {
            match &mut p.intercalee {
                Some(ic) => ic.lecteur.basculer(),
                None => p.lecteur.basculer(),
            }
        }
        ui.same_line();
        if bouton_forme(ui, "stop", Forme::Stop, false, "Stop : revient d'où la lecture est partie") {
            if p.intercalee.is_some() { p.sortir_de_l_intercalee() } else { p.lecteur.stop() }
        }
        ui.same_line();
        if bouton_forme(ui, "avancer", Forme::Avancer, false, "5 s en avant (L)") {
            p.lecteur.aller_a(t + 5.0);
        }
        ui.same_line();
        if bouton_forme(ui, "fin", Forme::Fin, false, "À la fin") {
            p.lecteur.aller_a(p.montage.duree);
        }
        ui.same_line();
        // RELIRE EN 5 MINUTES (08/12/2026, `docs/quinze-idees.md`, idée 9) : ×2, la voix à la même hauteur.
        let vite = p.lecteur.vitesse() > 1.0;
        let _couleur = vite.then(|| ui.push_style_color(StyleColor::Button, charte::c(charte::ACCENT)));
        if ui.small_button("×2") {
            p.lecteur.regler_vitesse(if vite { 1.0 } else { 2.0 });
        }
        drop(_couleur);
        if ui.is_item_hovered() {
            ui.tooltip_text("Relire deux fois plus vite, la voix à la même hauteur. R pose une marque « à revoir », Tab y revient.");
        }
        ui.same_line();
        ui.dummy([10.0, 1.0]);
        ui.same_line();
        ui.text_colored(charte::c(charte::UNIT), format!("montée {}", temps(p.montage.duree_montee())));
    }

    fn panneau_inspecteur(&mut self, ui: &Ui) {
        // Les proportions de la caméra, pour poser la vignette dans un coin.
        let camera = self.vue.taille_camera().unwrap_or((16.0, 9.0));
        let Some(p) = &mut self.prise else { return };
        // Assez de place à droite des champs pour leur nom entier.
        let _largeur = ui.push_item_width(ui.content_region_avail()[0] - 150.0);
        let gras = self.gras;
        let titre = |ui: &Ui, t: &str| {
            let _f = gras.map(|f| ui.push_font(f));
            ui.text(t);
        };
        // Un champ de nombre : la valeur changée entre dans l'historique.
        let mut avant: Option<noyau::montage::Montage> = None;
        let nombre = |ui: &Ui, nom: &str, v: &mut f64, pas: f64| -> bool {
            let mut f = *v as f32;
            let change = ui.input_float(nom, &mut f);
            if change && (f as f64 - *v).abs() > 1e-6 {
                *v = noyau::arrondi::arrondi(f as f64, 3).max(0.0);
                let _ = pas;
                return true;
            }
            false
        };
        let copie = p.montage.clone();
        let mut change = false;
        match p.choix {
            Some(Choix { sorte: Sorte::Zoom, indice }) if indice < p.montage.zooms.len() => {
                titre(ui, &format!("Zoom n° {}", indice + 1));
                let z = &mut p.montage.zooms[indice];
                change |= ui.checkbox("Actif", &mut z.actif);
                if ui.is_item_hovered() {
                    ui.tooltip_text("Décoché, ce zoom reste proposé mais ne s'applique pas, dans la visionneuse ni au rendu.");
                }
                change |= nombre(ui, "Début (s)", &mut z.debut, 0.1);
                change |= nombre(ui, "Fin (s)", &mut z.fin, 0.1);
                change |= nombre(ui, "Grossissement", &mut z.facteur, 0.05);
                change |= nombre(ui, "Centre x (0-1)", &mut z.cx, 0.01);
                change |= nombre(ui, "Centre y (0-1)", &mut z.cy, 0.01);
                ui.text_colored(charte::c(charte::UNIT), format!("origine : {}  {}", z.origine, z.libelle));
                ui.text_wrapped("Dans la visionneuse, à l'arrêt : glisser dans le cadre le déplace, un coin le retaille, tracer à côté en fait un autre, la molette grossit.");
            }
            Some(Choix { sorte: Sorte::Etiquette, indice }) if indice < p.montage.etiquettes.len() => {
                titre(ui, "Étiquette");
                let e = &mut p.montage.etiquettes[indice];
                change |= ui.input_text("Texte", &mut e.texte).build();
                change |= nombre(ui, "Début (s)", &mut e.debut, 0.1);
                change |= nombre(ui, "Fin (s)", &mut e.fin, 0.1);
                let genres = ["reglage", "touche", "atelier", "fenetre"];
                let mut i = genres.iter().position(|g| *g == e.genre).unwrap_or(0);
                if ui.combo_simple_string("Genre", &mut i, &genres) {
                    e.genre = genres[i].into();
                    change = true;
                }
            }
            Some(Choix { sorte: Sorte::SousTitre, indice }) if indice < p.montage.sous_titres.len() => {
                titre(ui, "Sous-titre");
                let s = &mut p.montage.sous_titres[indice];
                change |= ui.input_text_multiline("##texte", &mut s.texte, [-1.0, 80.0]).build();
                change |= nombre(ui, "Début (s)", &mut s.debut, 0.1);
                change |= nombre(ui, "Fin (s)", &mut s.fin, 0.1);
            }
            Some(Choix { sorte: Sorte::Coupe, indice }) if indice < p.montage.coupes.len() => {
                titre(ui, "Coupe");
                let c = &mut p.montage.coupes[indice];
                change |= ui.checkbox("Active", &mut c.active);
                let vitesses = ["coupée", "×2", "×4", "×8"];
                let valeurs = [0.0, 2.0, 4.0, 8.0];
                let mut i = valeurs.iter().position(|v| *v == c.vitesse).unwrap_or(0);
                if ui.combo_simple_string("Passage", &mut i, &vitesses) {
                    c.vitesse = valeurs[i];
                    change = true;
                }
                change |= nombre(ui, "Début (s)", &mut c.debut, 0.1);
                change |= nombre(ui, "Fin (s)", &mut c.fin, 0.1);
                ui.text_colored(charte::c(charte::UNIT), format!("origine : {}", c.origine));
            }
            Some(Choix { sorte: Sorte::Insertion, indice }) if indice < p.montage.insertions.len() => {
                titre(ui, "Vidéo insérée");
                let i = &mut p.montage.insertions[indice];
                ui.text_wrapped(i.video.rsplit('/').next().unwrap_or(&i.video));
                let modes = ["intercalée", "par-dessus"];
                let mut m = usize::from(i.par_dessus());
                if ui.combo_simple_string("Pose", &mut m, &modes) {
                    i.mode = if m == 1 { "dessus" } else { "intercalee" }.into();
                    change = true;
                }
                change |= nombre(ui, "Arrive à (s)", &mut i.t, 0.1);
                change |= nombre(ui, "Début gardé (s)", &mut i.debut, 0.1);
                change |= nombre(ui, "Fin gardée (s)", &mut i.fin, 0.1);
                ui.text_colored(charte::c(charte::UNIT), format!("durée {}", temps(i.duree())));
            }
            Some(Choix { sorte: Sorte::Chapitre, indice }) if indice < p.montage.chapitres.len() => {
                titre(ui, "Chapitre");
                let c = &mut p.montage.chapitres[indice];
                change |= ui.input_text("Titre", &mut c.titre).build();
                change |= nombre(ui, "Instant (s)", &mut c.t, 0.1);
                ui.text_wrapped("Le premier chapitre sera à 0:00 sur YouTube. Il en faut 3 au moins, à 10 s l'un de l'autre.");
            }
            Some(Choix { sorte: Sorte::Clic, indice }) if indice < p.montage.clics.len() => {
                titre(ui, "Clic");
                let c = &mut p.montage.clics[indice];
                change |= nombre(ui, "Instant (s)", &mut c.t, 0.1);
            }
            Some(Choix { sorte: Sorte::Webcam, indice }) if indice < p.montage.en_grand().len() => {
                titre(ui, "Webcam en grand");
                if let Some(e) = p.montage.webcam.as_mut().and_then(|w| w.en_grand.get_mut(indice)) {
                    change |= nombre(ui, "Début (s)", &mut e.debut, 0.1);
                    change |= nombre(ui, "Fin (s)", &mut e.fin, 0.1);
                }
                ui.text_wrapped("La webcam cache l'écran pour parler aux gens : elle grandit au début, revient en vignette à la fin. Les sous-titres restent.");
            }
            _ => {
                titre(ui, "Réglages du montage");
                let r = &mut p.montage.reglages;
                change |= ui.checkbox("Montrer les zooms", &mut r.montrer_zooms);
                if ui.is_item_hovered() {
                    ui.tooltip_text("Décochée : l'image reste entière, dans la visionneuse et au rendu. Les zooms restent sur leur piste : recocher les ramène.");
                }
                change |= ui.checkbox("Montrer les clics", &mut r.montrer_clics);
                change |= ui.checkbox("Montrer les étiquettes", &mut r.montrer_etiquettes);
                if ui.is_item_hovered() {
                    ui.tooltip_text(
                        "Éteintes par défaut : le rond orange du clic suffit. Rallumées, elles restent une à la fois : un menu et l'article cliqué se disent ensemble (« Aide › Nouveautés »), et le titre d'une boîte qui s'ouvre ne se répète pas juste après.",
                    );
                }
                change |= ui.checkbox("Mettre le réglage en lumière", &mut r.mettre_en_lumiere);
                if ui.is_item_hovered() {
                    ui.tooltip_text("Cochée : le reste de l'image s'assombrit autour du réglage cliqué. Sans effet si « Montrer les étiquettes » est décochée (rien à entourer). Éteinte par défaut : l'étiquette orange et le rond du clic suffisent, sans foncer l'écran.");
                }
                change |= ui.checkbox("Montrer les sous-titres", &mut r.montrer_sous_titres);
                change |= ui.checkbox("Incruster les sous-titres dans l'image", &mut r.incruster_sous_titres);
                change |= ui.checkbox("Carton « Réalisé avec VerdierCAM » à la fin", &mut r.carton_fin);
                if ui.is_item_hovered() {
                    ui.tooltip_text("8,6 s à la fin, au rendu : le logo, « Réalisé avec VerdierCAM », verdiercam.fr, « Le Générique » dessous. Sur la vidéo avec vignette ; sans vignette écrite, sur le montage YouTube.");
                }
                // UNE MUSIQUE DOUCE SOUS LES PASSAGES SANS VOIX (08/12/2026, `docs/quinze-idees.md`, idée 15).
                let dossier_prise = p.video.parent().unwrap_or(Path::new(".")).to_path_buf();
                match r.musique.clone() {
                    None => {
                        if ui.button("Musique : choisir un fichier…")
                            && let Some(f) = choisir_un_fichier(&dossier_prise, "Une musique douce sous les passages sans voix", FILTRE_SONS)
                        {
                            // Relative au dossier de la prise, comme les vidéos insérées : elle suit la prise rangée avec elle.
                            let nom = f.strip_prefix(&dossier_prise).unwrap_or(&f).to_string_lossy().into_owned();
                            r.musique = Some(nom);
                            change = true;
                        }
                        if ui.is_item_hovered() {
                            ui.tooltip_text("Au rendu, elle joue doucement sous toute la vidéo et baisse toute seule quand tu parles. Pas sous le carton de fin.");
                        }
                    }
                    Some(m) => {
                        let nom = Path::new(&m).file_name().map_or(m.clone(), |n| n.to_string_lossy().into_owned());
                        ui.text_wrapped(format!("Musique : {nom}, baissée sous la voix."));
                        if ui.small_button("Retirer la musique") {
                            r.musique = None;
                            change = true;
                        }
                    }
                }
                let mut fondu = r.fondu as f32;
                ui.set_next_item_width(120.0);
                if ui.slider_f32("Fondu aux coupes (s)", &mut fondu, 0.0, 1.0) {
                    r.fondu = (fondu as f64 * 10.0).round() / 10.0;
                    change = true;
                }
                if ui.is_item_hovered() {
                    ui.tooltip_text("Image et son se fondent à chaque coupe, au rendu. 0 : coupes franches.");
                }
                let mut cale = r.decalage_journal;
                if nombre(ui, "Calage des gestes (s)", &mut cale, 0.05) {
                    r.decalage_journal = cale;
                    change = true;
                }
                // LES TEMPS MORTS PROPOSÉS (06/12/2026). Sans journal des gestes, le Monteur ne sait pas si l'on agit en
                // silence : les temps morts sont seulement proposés, décochés. Il fallait les cocher un par un (296 pour
                // les 30 min du gnome, Christophe : « j'ai pas les coupures »). Depuis l'idée 6 (07/12/2026), le sûr est
                // déjà coché à la préparation : il ne reste ici que le douteux.
                let proposes = p.montage.coupes.iter().filter(|c| c.origine == "temps mort" && !c.active).count();
                if proposes > 0 {
                    ui.separator();
                    ui.text_wrapped(format!(
                        "{proposes} temps mort(s) proposé(s), pas coupé(s) : sans journal des gestes, le Monteur ne sait pas si tu agis en silence."
                    ));
                    if ui.button_with_size(format!("Couper les {proposes} temps morts##couper_temps_morts"), [0.0, 0.0]) {
                        for c in p.montage.coupes.iter_mut().filter(|c| c.origine == "temps mort") {
                            c.active = true;
                        }
                        change = true;
                    }
                    if ui.is_item_hovered() {
                        ui.tooltip_text("Les coche tous. Chacun se décoche ensuite dans la ligne de temps s'il fallait garder ce passage.");
                    }
                }
                // LES ZOOMS ÉTEINTS D'OFFICE (11/12/2026, Christophe : « ça me donne le tournis »). Le Monteur
                // propose toujours ses zooms, mais aucun ne s'applique tout seul : à allumer un par un, dans ce
                // panneau ou la ligne de temps.
                let zooms_proposes = p.montage.zooms.iter().filter(|z| !z.actif).count();
                if zooms_proposes > 0 {
                    ui.separator();
                    ui.text_wrapped(format!("{zooms_proposes} zoom(s) proposé(s), pas allumé(s) : à choisir un par un, ligne de temps."));
                    if ui.button_with_size(format!("Allumer les {zooms_proposes} zooms##allumer_zooms"), [0.0, 0.0]) {
                        for z in p.montage.zooms.iter_mut() {
                            z.actif = true;
                        }
                        change = true;
                    }
                    if ui.is_item_hovered() {
                        ui.tooltip_text("Les allume tous. Chacun s'éteint ensuite dans la ligne de temps s'il donne le tournis.");
                    }
                }
                let (lv, hv) = (p.montage.largeur.max(1) as f64, p.montage.hauteur.max(1) as f64);
                if let Some(w) = &mut p.montage.webcam {
                    ui.separator();
                    titre(ui, "Webcam");
                    change |= ui.checkbox("Montrer la webcam", &mut w.montrer);
                    let mut taille = (w.largeur * 100.0) as f32;
                    ui.set_next_item_width(120.0);
                    let (min, max) = ((noyau::montage::WEBCAM_MIN * 100.0) as f32, (noyau::montage::WEBCAM_MAX * 100.0) as f32);
                    let bouge = match dear_imgui_rs::NumericFormat::<f32>::new("%.0f %%".to_string()) {
                        Ok(f) => ui.slider_config("Taille (largeur)", min, max).display_format(f).build(&mut taille),
                        Err(_) => ui.slider_f32("Taille (largeur)", &mut taille, min, max),
                    };
                    if bouge {
                        w.largeur = (taille as f64).round() / 100.0;
                        change = true;
                    }
                    // Les quatre coins, à 2 % des bords.
                    let haut = w.largeur * lv / (camera.0 / camera.1) / hv;
                    let (gauche, droite, en_haut, en_bas) = (0.02, 1.0 - w.largeur - 0.02, 0.03, 1.0 - haut - 0.03);
                    for (i, (nom, x, y)) in [("Haut gauche", gauche, en_haut), ("Haut droite", droite, en_haut), ("Bas gauche", gauche, en_bas), ("Bas droite", droite, en_bas)].into_iter().enumerate() {
                        if i % 2 == 1 {
                            ui.same_line();
                        }
                        if ui.button_with_size(format!("{nom}##coin_webcam"), [110.0, 0.0]) {
                            (w.x, w.y) = (noyau::arrondi::arrondi(x, 3), noyau::arrondi::arrondi(y.max(0.0), 3));
                            change = true;
                        }
                    }
                    change |= nombre(ui, "Calage de la webcam (s)", &mut w.decalage, 0.05);
                    if ui.is_item_hovered() {
                        ui.tooltip_text("La seconde de la webcam au début de la prise : mesurée en filmant. Plus grand, elle montre plus tard.");
                    }
                    ui.text_wrapped("Dans la visionneuse, à l'arrêt : glisser la webcam la déplace, son coin bas droit la retaille. W la passe en grand à la tête de lecture (W encore : la ramène), ou glisser dans la piste Webcam.");
                }
                ui.separator();
                ui.text_wrapped("Un clic sur un élément de la ligne de temps le montre ici.");
            }
        }
        if change {
            avant = Some(copie);
        }
        if let Some(m) = avant {
            // L'état d'avant le changement entre dans l'historique.
            let apres = std::mem::replace(&mut p.montage, m);
            p.retenir();
            p.montage = apres;
            p.modifie();
        }
    }
}

impl Application for Monteur {
    fn configure_imgui(&mut self, context: &mut InitContext<'_>) -> Result<(), RunError> {
        let etape = ApplicationStage::ConfigureImgui;
        let police = |o| StbTrueTypeFontData::from_slice(o).map_err(|e| RunError::application(etape, e));
        let (inter, gras, mono) = (police(INTER)?, police(INTER_GRAS)?, police(MONO)?);
        let imgui = context.imgui();
        let atlas = imgui.font_atlas();
        atlas.add_font(&[FontSource::stb_truetype_with_size(inter, 15.0)]);
        self.gras = Some(atlas.add_font(&[FontSource::stb_truetype_with_size(gras, 15.0)]));
        self.mono = Some(atlas.add_font(&[FontSource::stb_truetype_with_size(mono, 15.0)]));
        charte::appliquer(imgui.style_mut());
        imgui.set_clipboard_backend(presse_papiers::PourImgui);
        Ok(())
    }

    fn initialized(&mut self, _c: &mut InitializedContext<'_>, _g: &mut GpuContext<'_>) -> Result<(), RunError> {
        Ok(())
    }

    /// FERMER PENDANT UN TÉLÉCHARGEMENT (23/11/2026, Christophe : « si je ferme le Monteur, ça va couper le
    /// téléchargement ») : la fenêtre ne se ferme pas tout de suite, une boîte le demande d'abord.
    /// FERMER PENDANT UN RENDU (11/12/2026, Christophe : « j'ai voulu arrêter le réel en cliquant sur
    /// "Arrêter le rendu" et j'ai la fenêtre qui est devenue toute grise ») : jamais en attendant son fil
    /// depuis l'interface (ça gèlerait la fenêtre, KDE la grise) ; l'arrêt est demandé, LA FILE EST MISE EN
    /// PAUSE (point 1, relecture du 11/12/2026 : sans ça, le rendu qui finissait juste après enchaînait le
    /// suivant avant que la fenêtre ne se ferme), et la fermeture attend que `frame` le voie fini
    /// (`fermeture_apres_rendu`), sans jamais bloquer l'interface.
    fn event(&mut self, context: &mut EventContext<'_>) -> Result<(), RunError> {
        if context.exit_requested() && self.telechargement.is_some() && !self.quitter {
            context.cancel_exit();
            self.ouvrir_quitter = true;
        }
        if context.exit_requested() && self.rendu.is_some() {
            context.cancel_exit();
            if let Some(r) = &self.rendu {
                r.suivi.arret.store(true, std::sync::atomic::Ordering::Relaxed);
                r.suivi.arret_utilisateur.store(true, std::sync::atomic::Ordering::Relaxed);
            }
            self.file_en_pause = true;
            self.fermeture_apres_rendu = true;
            self.message = "Fermeture : le rendu en cours s'arrête…".into();
        }
        Ok(())
    }

    fn gpu_lost(&mut self, g: &mut GpuContext<'_>) -> Result<(), RunError> {
        self.vue.perdre(g.gpu());
        self.miniatures.liberer(g.gpu());
        self.vignette.liberer(g.gpu());
        self.bande.liberer(g.gpu());
        Ok(())
    }

    fn frame(&mut self, context: &mut FrameContext<'_>) -> Result<(), RunError> {
        if self.quitter {
            context.request_exit();
        }
        if let Some(mut s) = self.scenario.take() {
            let fin = s.avancer(self);
            self.scenario = Some(s);
            if fin {
                context.request_exit();
            }
        }
        self.suivre_capture();
        self.suivre_midi();
        // La liste suit le dossier toute seule : une prise d'OBS y apparaît en quelques secondes.
        if self.regarde.elapsed().as_secs() >= 2 {
            self.regarde = std::time::Instant::now();
            // La même lecture que la liste (sans les ignorées) : sinon elle se referait sans fin.
            if Dossier::lire(&self.dossier.chemin, &self.fiches).prises != self.dossier.prises {
                self.a_changer = Some(self.dossier.chemin.clone());
            }
        }
        if std::mem::take(&mut self.youtube.demande) && self.envoi.is_none() {
            self.envoyer();
        }
        if let Some(e) = self.youtube.ecrire_si_besoin(false) {
            self.message = e;
        }
        if let Some(fin) = self.envoi.as_mut().and_then(|e| e.suivre()) {
            self.envoi = None;
            self.message = fin.message;
            if let Some(id) = fin.youtube_id {
                let f = self.fiches.fiches.entry(noyau::videos::cle(&fin.video)).or_default();
                f.youtube_id = id;
                f.envoyee_le = noyau::maintenant();
                self.ecrire_fiches();
                self.a_changer = Some(self.dossier.chemin.clone());
            }
        }
        if let Some(r) = self.rendu.as_mut()
            && r.images.is_none()
            && r.suivi.faites.load(std::sync::atomic::Ordering::Relaxed) > 0
        {
            r.images = Some(std::time::Instant::now());
        }
        if let Some(fini) = self.rendu.as_ref().and_then(|r| r.fin.try_recv().ok()) {
            if let Some(r) = self.rendu.take() {
                let duree = r.debut.elapsed().as_secs_f64();
                let _ = r.fil.join();
                if let Some(t) = self.file.iter_mut().find(|t| matches!(t.etat, EtatTravail::EnCours)) {
                    t.etat = EtatTravail::Fini { secondes: duree, erreur: fini.as_ref().err().cloned() };
                }
                self.message = match fini {
                    Ok(compte) => format!("{compte} En {:.0} s.", duree),
                    Err(e) => e,
                };
            }
            self.a_changer = Some(self.dossier.chemin.clone());
            self.lancer_suivant();
        }
        // FERMER PENDANT UN RENDU (11/12/2026) : la fermeture, annulée dans `event`, se termine ici une fois
        // que le rendu (arrêté plus haut) se voit vraiment fini — jamais en attendant son fil.
        if self.fermeture_apres_rendu && self.rendu.is_none() {
            context.request_exit();
        }
        if let Some(r) = &self.prise_choisie
            && let Ok(choix) = r.try_recv()
        {
            self.prise_choisie = None;
            if let Some(chemin) = choix {
                match noyau::videos::deplacer(&mut self.fiches, &chemin_fiches(), &chemin, &self.dossier.chemin.clone()) {
                    Ok(v) => {
                        self.a_changer = Some(self.dossier.chemin.clone());
                        self.a_ouvrir = Some(v);
                    }
                    Err(e) => self.message = e.0,
                }
            }
        }
        if let Some(r) = &self.projet_choisi
            && let Ok(choix) = r.try_recv()
        {
            self.projet_choisi = None;
            if let Some(chemin) = choix {
                self.ouvrir_fichier_projet(chemin);
            }
        }
        if let Some(r) = &self.projet_a_ecrire
            && let Ok(choix) = r.try_recv()
        {
            self.projet_a_ecrire = None;
            match choix {
                Some(chemin) => self.projet_choisi_pour_ecrire(chemin),
                None => self.message = "Projet non enregistré.".into(),
            }
        }
        if let Some(r) = &self.verdiercam_choisi
            && let Ok(choix) = r.try_recv()
        {
            self.verdiercam_choisi = None;
            match choix {
                Some(chemin) => {
                    let note = noyau::systeme::chemin_verdiercam_choisi();
                    let ecrit = note.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::write(&note, chemin.to_string_lossy().as_bytes()));
                    if let Err(e) = ecrit {
                        eprintln!("{} : {e}", note.display());
                    }
                    self.filmer();
                }
                None => self.message = "VerdierCAM n'a pas été choisi : rien n'est lancé.".into(),
            }
        }
        if let Some(d) = self.a_changer.take() {
            self.changer_de_dossier(d);
        }
        if let Some(v) = self.a_ouvrir.take() {
            if self.fiches_sales {
                self.ecrire_fiches();
            }
            self.ouvrir(v);
            let a_preparer = matches!((self.a_preparer.take(), &self.prise), (Some(f), Some(p)) if p.video == f);
            if a_preparer {
                self.lancer_la_preparation();
            } else {
                self.proposer_le_nom();
            }
        }
        if let Some(r) = &self.import
            && let Ok(resultat) = r.try_recv()
        {
            self.import = None;
            match resultat {
                Ok(Some((video, duree, par_dessus, t))) => {
                    if let Some(p) = &mut self.prise {
                        p.ajouter_insertion(video, duree, par_dessus, t);
                    }
                    self.message = "Vidéo posée : elle se règle dans l'inspecteur.".into();
                }
                Ok(None) => self.message = "Aucune vidéo choisie.".into(),
                Err(e) => self.message = e,
            }
        }
        if let Some(p) = &mut self.prise {
            if let Some(m) = p.suivre_le_fond() {
                self.message = m;
            }
            if let Some(m) = p.suivre_les_insertions() {
                self.message = m;
            }
            // En lecture, les passages coupés se sautent et les accélérés passent accélérés, comme
            // au rendu : l'image va plus vite, le son reste à sa vitesse.
            if p.lecteur.en_lecture() {
                let t = p.lecteur.position();
                if let Some((_, b)) = p.montage.coupes_actives().into_iter().find(|&(a, b)| a <= t && t < b - 0.05) {
                    p.lecteur.aller_a(b);
                } else {
                    match p.montage.vitesse_a(t) {
                        v if v > 1.0 && !p.lecteur.en_passage() => p.lecteur.commencer_passage(v),
                        v if v <= 1.0 && p.lecteur.en_passage() => p.lecteur.aller_a(t),
                        _ => {}
                    }
                }
            }
            if let Some(e) = p.ecrire_si_besoin(false) {
                self.message = e;
            }
        }
        let sans_zoom = self
            .prise
            .as_ref()
            .is_some_and(|p| matches!(p.choix, Some(Choix { sorte: Sorte::Zoom, .. })) && !p.lecteur.en_lecture());
        let image = match &mut self.prise {
            Some(p) => self.vue.preparer(context.gpu(), p, &self.polices, sans_zoom),
            None => None,
        };
        // Au début du tour, avant tout dessin : ce tour-ci ne doit plus citer les anciennes textures
        // (libérées à la fin d'un tour, « Invalid texture ID » arrêtait tout).
        if std::mem::take(&mut self.relire) {
            self.miniatures.liberer(context.gpu());
            self.miniatures = miniatures::Miniatures::lancer(self.dossier.prises.iter().map(|p| p.0.clone()).collect());
        }
        if std::mem::take(&mut self.bande_neuve) {
            self.bande.liberer(context.gpu());
            self.bande = match &self.prise {
                Some(p) => miniatures::Bande::lancer(p.video.clone(), p.infos.duree),
                None => miniatures::Bande::vide(),
            };
        }
        let bande = self.bande.preparer(context.gpu());
        self.miniatures.recevoir(context.gpu());
        let textures = self.miniatures.textures(context.gpu());
        let cle_fiche = self.prise.as_ref().map(|p| noyau::videos::cle(&p.video));
        let fiche = cle_fiche.as_ref().map(|c| self.fiches.fiches.entry(c.clone()).or_default());
        let apercu = self.vignette.preparer(context.gpu(), fiche, &self.polices);
        let ui = context.ui();
        self.touches(ui);

        if let Some(barre) = ui.begin_main_menu_bar() {
            if let Some(m) = ui.begin_menu("Fichier") {
                if ui.menu_item("Nouveau projet…") {
                    let cle = self.prise.as_ref().map(|p| noyau::videos::cle(&p.video)).unwrap_or_default();
                    self.nom_projet = self.fiches.fiches.get(&cle).map(|f| f.titre.clone()).unwrap_or_default();
                    self.ouvrir_boite = true;
                }
                if let Some(o) = ui.begin_menu("Ouvrir un projet") {
                    if ui.menu_item("Copies d'écran") {
                        self.a_changer = Some(self.copies.clone());
                    }
                    ui.separator();
                    for p in self.projets.clone() {
                        if ui.menu_item(p.file_name().unwrap_or_default().to_string_lossy()) {
                            self.a_changer = Some(p);
                        }
                    }
                    ui.separator();
                    if ui.menu_item("Un fichier .monteur…") {
                        self.projet_choisi = Some(Self::dialogue(self.racine.clone(), "Ouvrir un projet", FILTRE_PROJETS));
                    }
                    o.end();
                }
                let dans_projet = self.dossier.chemin.starts_with(&self.racine);
                if ui.menu_item_enabled_selected_no_shortcut("Ajouter une prise au projet…", false, dans_projet) {
                    self.prise_choisie = Some(Self::dialogue(self.copies.clone(), "Ajouter une prise au projet", FILTRE_VIDEOS));
                }
                if ui.menu_item_enabled_selected_no_shortcut("Fermer le projet", false, dans_projet) {
                    self.fermer_projet();
                }
                let prise_en_projet = self.prise.as_ref().is_some_and(|p| p.dossier().starts_with(&self.racine));
                if ui.menu_item_enabled_selected_no_shortcut("Ranger cette vidéo dans son dossier…", false, self.prise.is_some() && !prise_en_projet) {
                    self.proposer_le_rangement();
                }
                if ui.menu_item_enabled_selected_no_shortcut("Remettre dans Copies d'écran", false, prise_en_projet) {
                    self.remettre_dans_copies();
                }
                if ui.menu_item("Ouvrir le dossier sur le disque") {
                    self.ouvrir_le_dossier();
                }
                ui.separator();
                if ui.menu_item_enabled_selected_with_shortcut("Enregistrer le projet", "Ctrl+S", false, self.prise.is_some()) {
                    self.enregistrer_projet(false);
                }
                if ui.menu_item_enabled_selected_with_shortcut("Enregistrer le projet sous…", "Ctrl+Maj+S", false, self.prise.is_some()) {
                    self.enregistrer_projet(true);
                }
                if ui.menu_item("Rendre…") {
                    self.fenetre_rendre = true;
                }
                ui.separator();
                // Hors du ruban depuis l'idée 3 (07/12/2026) : le bouton Filmer y filme VerdierCAM.
                if ui.menu_item_enabled_selected_no_shortcut("Filmer une autre fenêtre ou tout l'écran…", false, self.capture.is_none()) {
                    self.capture_prevue = None;
                    self.filmer_ecran();
                }
                // Hors du ruban depuis le 23/11/2026 : il y doublait « Filmer » (alors « Filmer une fenêtre ») (Christophe : « j'ai
                // l'impression que 2 font double emploi »). Il reste ici, pour une vidéo vite faite d'un bug.
                if ui.menu_item_enabled_selected_no_shortcut("Enregistrement simple…", false, self.capture.is_none()) {
                    self.capture_prevue = None;
                    self.filmer_simple();
                }
                // LES DEUX ÉCRANS ENSEMBLE, EN OPTION (08/12/2026, `docs/quinze-idees.md`, idée 14) : au lieu de basculer,
                // l'autre écran dans un coin. Lu à l'arrêt de la prise, quand les écrans se collent. Pas sous Windows
                // (10/12/2026) : les deux écrans n'y sont pas encore filmés (`docs/deux-ecrans.md`, étape 4), et
                // l'appel cassait sa construction.
                #[cfg(not(windows))]
                {
                    let medaillon = capture::medaillon_choisi();
                    if ui.menu_item_enabled_selected_no_shortcut("Deux écrans : l'autre en médaillon", medaillon, true) {
                        let r = if medaillon { std::fs::remove_file(capture::chemin_medaillon()) } else { std::fs::write(capture::chemin_medaillon(), b"") };
                        self.message = match r {
                            Err(e) => format!("Le choix ne s'écrit pas : {e}"),
                            Ok(()) if medaillon => "Deux écrans : la vidéo basculera de l'un à l'autre, selon ta souris.".into(),
                            Ok(()) => "Deux écrans : l'écran de ta souris en entier, l'autre en médaillon dans un coin.".into(),
                        };
                    }
                    if ui.is_item_hovered() {
                        ui.tooltip_text("Avec deux écrans : l'autre au quart de la largeur, en bas, du côté où la souris n'est pas, au lieu de basculer.");
                    }
                }
                // La webcam filmée avec chaque prise (pas avec l'enregistrement simple), puis incrustée au montage.
                let avec = self.camera_choisie.is_some();
                if ui.menu_item_enabled_selected_no_shortcut("Filmer aussi la webcam", avec, self.capture.is_none()) {
                    if avec { self.oublier_camera() } else { self.choisir_camera(None) }
                }
                if avec && self.capture.is_none() {
                    let cameras = self.cameras().to_vec();
                    if cameras.len() > 1
                        && let Some(sous) = ui.begin_menu("Quelle webcam")
                    {
                        for c in cameras {
                            if ui.menu_item_enabled_selected_no_shortcut(&c.nom, self.camera_choisie.as_ref() == Some(&c.entree), true) {
                                self.choisir_camera(Some(c.entree.clone()));
                            }
                        }
                        sous.end();
                    }
                }
                let n = self.selection.nombre();
                if n > 1 {
                    if ui.menu_item(format!("Mettre les {n} prises choisies à la corbeille…")) {
                        self.demander_corbeille(self.selection.choisies_dans(&self.chemins_des_prises()));
                    }
                } else if ui.menu_item_enabled_selected_no_shortcut("Mettre la prise à la corbeille…", false, self.prise.is_some())
                    && let Some(p) = &self.prise
                {
                    self.demander_corbeille(vec![p.video.clone()]);
                }
                m.end();
            }
            if let Some(m) = ui.begin_menu("Édition") {
                let (d, r) = self.prise.as_ref().map_or((false, false), |p| (p.peut_defaire(), p.peut_refaire()));
                if ui.menu_item_enabled_selected_with_shortcut("Annuler", "Ctrl+Z", false, d)
                    && let Some(p) = &mut self.prise
                {
                    p.defaire();
                }
                if ui.menu_item_enabled_selected_with_shortcut("Rétablir", "Ctrl+Maj+Z", false, r)
                    && let Some(p) = &mut self.prise
                {
                    p.refaire();
                }
                if ui.menu_item_with_shortcut("Supprimer l'élément", "Suppr")
                    && let Some(p) = &mut self.prise
                {
                    p.supprimer_choix();
                }
                m.end();
            }
            if let Some(m) = ui.begin_menu("Montage") {
                let pret = self.prise.as_ref().is_some_and(|p| p.preparation.is_none());
                if ui.menu_item("Nettoyer la voix…") {
                    self.voix.ouvrir();
                }
                if ui.menu_item_enabled_selected_no_shortcut("Préparer le montage", false, pret) {
                    self.lancer_la_preparation();
                }
                if ui.menu_item_enabled_selected_no_shortcut("Proposer les chapitres", false, pret)
                    && let Some(p) = &mut self.prise
                {
                    let dossiers = noyau::rangement::dossiers_du_journal(&p.video, &chemin_fiches().with_file_name("gestes"));
                    self.message = p.proposer_chapitres(&dossiers);
                }
                if ui.menu_item_enabled_selected_no_shortcut("Refaire les sous-titres", false, pret)
                    && let Some(p) = &mut self.prise
                {
                    p.refaire_les_sous_titres();
                    self.message = "Transcription de la voix (whisper, sur ce poste)…".into();
                }
                ui.separator();
                if ui.menu_item_enabled_selected_no_shortcut("Télécharger le modèle des sous-titres…", false, self.telechargement.is_none()) {
                    self.ouvrir_modele = true;
                }
                if let Some(l) = ui.begin_menu("Langue des sous-titres") {
                    let actuelle = noyau::sous_titres::langue();
                    for (code, nom) in noyau::sous_titres::LANGUES {
                        if ui.menu_item_enabled_selected_no_shortcut(nom, actuelle == code, true) {
                            self.message = match noyau::sous_titres::ecrire_langue(code) {
                                Ok(()) => format!("Sous-titres en {} : Montage › Refaire les sous-titres pour la prise ouverte.", nom.to_lowercase()),
                                Err(e) => format!("Langue non gardée : {e}"),
                            };
                        }
                    }
                    l.end();
                }
                m.end();
            }
            if let Some(m) = ui.begin_menu("Aide") {
                if ui.menu_item("Ce qu'il faut…") {
                    self.ouvrir_ce_qu_il_faut = true;
                }
                if ui.menu_item("Mode d'emploi")
                    && let Err(e) = aide::ouvrir_le_mode_d_emploi()
                {
                    self.message = format!("Mode d'emploi non ouvert : {e}");
                }
                ui.separator();
                if ui.menu_item("À propos du Monteur VerdierCAM") {
                    self.ouvrir_a_propos = true;
                }
                m.end();
            }
            barre.end();
        }

        // La fenêtre hôte des panneaux, entre la barre de menus et la barre d'état.
        let vp = ui.main_viewport();
        ui.set_next_window_viewport(vp.id());
        let (pos, mut taille) = (vp.work_pos(), vp.work_size());
        ui.window("ruban")
            .flags(WindowFlags::NO_DECORATION | WindowFlags::NO_MOVE | WindowFlags::NO_DOCKING | WindowFlags::NO_SAVED_SETTINGS)
            .position(pos, Condition::Always)
            .size([taille[0], RUBAN], Condition::Always)
            .build(|| self.ruban(ui));
        let pos = [pos[0], pos[1] + RUBAN];
        taille[1] -= 24.0 + RUBAN;
        let arrondi = ui.push_style_var(StyleVar::WindowRounding(0.0));
        let bord = ui.push_style_var(StyleVar::WindowBorderSize(0.0));
        let marge = ui.push_style_var(StyleVar::WindowPadding([0.0, 0.0]));
        let disposition = self.panneaux.disposition();
        let mut resultat = Ok(Id::default());
        ui.window("hote")
            .flags(
                WindowFlags::NO_TITLE_BAR
                    | WindowFlags::NO_RESIZE
                    | WindowFlags::NO_MOVE
                    | WindowFlags::NO_COLLAPSE
                    | WindowFlags::NO_BRING_TO_FRONT_ON_FOCUS
                    | WindowFlags::NO_NAV_FOCUS
                    | WindowFlags::NO_DOCKING,
            )
            .position(pos, Condition::Always)
            .size(taille, Condition::Always)
            .build(|| {
                let id = ui.get_id("panneaux");
                resultat = ui.dockspace().root_id(id).current_window(ui.content_region_avail()).layout(&disposition, DockLayoutApply::IfMissing).build();
            });
        marge.pop();
        bord.pop();
        arrondi.pop();
        resultat.map_err(|e| RunError::application(ApplicationStage::Frame, e))?;

        let panneaux = Panneaux::new();
        ui.window(&panneaux.prises).build(|| self.panneau_prises(ui, &textures));
        ui.window(&panneaux.visionneuse).build(|| self.panneau_visionneuse(ui, image));
        ui.window(&panneaux.vignette).build(|| {
            let Some(p) = &self.prise else {
                ui.text_colored(charte::c(charte::TEXT_2), "Choisir une prise à gauche.");
                return;
            };
            let (video, t, duree) = (p.video.clone(), p.lecteur.position(), p.infos.duree);
            let fiche = self.fiches.fiches.entry(noyau::videos::cle(&video)).or_default();
            if self.vignette.dessiner(ui, apercu, fiche, &video, t, duree, &self.polices, &mut self.message) {
                self.fiches_sales = true;
            }
        });
        ui.window(&panneaux.inspecteur).build(|| self.panneau_inspecteur(ui));
        ui.window(&panneaux.texte).build(|| self.panneau_texte(ui));
        ui.window(&panneaux.ligne).build(|| {
            self.barre_montage(ui);
            if let Some(p) = &mut self.prise {
                self.ligne.dessiner(ui, p, (&self.bande, bande));
                // Le clic droit valide une coupe commencée, à la tête de lecture.
                if p.coupe_commencee.is_some() && ui.is_window_hovered() && ui.is_mouse_clicked(MouseButton::Right) {
                    let t = p.lecteur.position();
                    self.message = p.marquer_coupe(t);
                }
            }
        });

        if std::mem::take(&mut self.montrer_vignette) {
            ui.set_window_focus(Some("Vignette###vignette"));
        }
        if std::mem::take(&mut self.montrer_texte) {
            ui.set_window_focus(Some("Texte###texte"));
        }
        if std::mem::take(&mut self.montrer_youtube) {
            ui.set_window_focus(Some("YouTube###youtube"));
        }
        ui.window(&panneaux.youtube).build(|| {
            let Some(p) = &self.prise else {
                ui.text_colored(charte::c(charte::TEXT_2), "Choisir une prise à gauche.");
                return;
            };
            let video = p.video.clone();
            let fiche = self.fiches.fiches.entry(noyau::videos::cle(&video)).or_default().clone();
            self.youtube.dessiner(ui, &fiche, &video, &p.montage, self.envoi.as_ref());
        });
        // Hors de l'onglet : il n'est dessiné que s'il est devant.
        if std::mem::take(&mut self.vignette.ecrite) {
            self.ecrire_fiches();
            self.a_changer = Some(self.dossier.chemin.clone());
        }
        self.boite_projet(ui);
        self.boite_corbeille(ui);
        self.boite_modele(ui);
        self.boite_quitter(ui);
        self.boite_ce_qu_il_faut(ui);
        self.boite_a_propos(ui);
        self.suivre_telechargement();
        #[cfg(windows)]
        self.boite_fenetre(ui);
        if self.fenetre_rendre {
            let mut ouverte = true;
            ui.window("Rendre le montage###rendre").opened(&mut ouverte).size([940.0, 640.0], Condition::FirstUseEver).build(|| {
                if let Some(_onglets) = ui.tab_bar("onglets_rendre") {
                    if let Some(_rendu) = ui.tab_item("Rendu") {
                        self.panneau_rendre(ui);
                    }
                    if let Some(_reels) = ui.tab_item("Réels") {
                        self.panneau_reels(ui);
                    }
                }
            });
            self.fenetre_rendre = ouverte;
        }
        let (video, t) = self.prise.as_ref().map_or((None, 0.0), |p| (Some(p.video.clone()), p.lecteur.position()));
        if self.voix.dessiner(ui, video.as_deref(), t, &chemin_voix(), &mut self.message)
            && let Some(p) = &mut self.prise
        {
            p.lecteur.arreter();
        }

        // La barre d'état.
        ui.window("etat")
            .flags(WindowFlags::NO_DECORATION | WindowFlags::NO_MOVE | WindowFlags::NO_DOCKING | WindowFlags::NO_SAVED_SETTINGS)
            .position([pos[0], pos[1] + taille[1]], Condition::Always)
            .size([taille[0], 24.0], Condition::Always)
            .build(|| {
                ui.text_colored(charte::c(charte::TEXT_2), &self.message);
                if let Some(r) = &self.rendu {
                    ui.same_line();
                    let etape = if r.suivi.vignette.load(std::sync::atomic::Ordering::Relaxed) {
                        "  vignette en tête…".to_string()
                    } else if r.suivi.carton.load(std::sync::atomic::Ordering::Relaxed) {
                        "  carton de fin en queue…".to_string()
                    } else {
                        format!("  rendu de {} : {:.0} %", r.nom, r.suivi.fraction() * 100.0)
                    };
                    ui.text_colored(charte::c(charte::ACCENT_HOVER), etape);
                    ui.same_line();
                    if ui.small_button("Arrêter le rendu") {
                        r.suivi.arret.store(true, std::sync::atomic::Ordering::Relaxed);
                        // UN ARRÊT VRAIMENT DEMANDÉ (11/12/2026) : `arret_utilisateur` ne sera jamais effacé par
                        // une reprise avec un autre encodeur (voir `rendu::rendre`), et la file se met en pause
                        // (ceux qui attendaient ne partent plus tout seuls).
                        r.suivi.arret_utilisateur.store(true, std::sync::atomic::Ordering::Relaxed);
                        self.file_en_pause = true;
                        self.message = "Arrêt demandé : la file est en pause, les réels qui restaient attendent.".into();
                    }
                }
                if let Some(t) = &self.telechargement {
                    ui.same_line();
                    ui.text_colored(charte::c(charte::ACCENT_HOVER), format!("  modèle des sous-titres : {:.0} %", t.avance() * 100.0));
                    ui.same_line();
                    if ui.small_button("Arrêter le téléchargement") {
                        t.arreter();
                    }
                }
                if let Some(nom) = &self.midi.branche {
                    ui.same_line_with_pos(taille[0] - 470.0);
                    ui.text_colored(charte::c(charte::UNIT), nom);
                }
                if let Some(p) = &self.prise {
                    if let Some(prep) = &p.preparation {
                        ui.same_line();
                        ui.text_colored(charte::c(charte::ACCENT_HOVER), format!("  préparation… {:.0} s", prep.debut.elapsed().as_secs_f64()));
                    }
                    ui.same_line_with_pos(taille[0] - 360.0);
                    if p.enregistre() {
                        ui.text_colored(charte::c(charte::SUCCES_TEXTE), "● enregistré");
                    } else {
                        ui.text_colored(charte::c(charte::ALERTE), "● à écrire");
                    }
                    ui.same_line_with_pos(taille[0] - 260.0);
                    ui.text_colored(charte::c(charte::UNIT), format!("image peinte en {:.1} ms · {:.0} i/s", self.vue.dernier_ms, ui.io().framerate()));
                }
            });
        Ok(())
    }

    fn shutdown(&mut self, _c: &mut dear_app::ShutdownContext<'_>) -> Result<(), RunError> {
        if let Some(e) = self.youtube.ecrire_si_besoin(true) {
            eprintln!("{e}");
        }
        // Un rendu en cours s'arrête proprement : pas de ffmpeg orphelin, pas de fichier partiel.
        if let Some(r) = self.rendu.take() {
            r.suivi.arret.store(true, std::sync::atomic::Ordering::Relaxed);
            let _ = r.fil.join();
        }
        // Un téléchargement en cours aussi : pas de curl orphelin (le morceau reçu reste, pour la reprise).
        drop(self.telechargement.take());
        if self.fiches_sales {
            self.ecrire_fiches();
        }
        if let Some(p) = &mut self.prise
            && let Some(e) = p.ecrire_si_besoin(true)
        {
            eprintln!("{e}");
        }
        Ok(())
    }
}

/// Copie une vidéo dans le projet et lit sa durée (dans un fil : une vidéo d'atelier pèse lourd).
fn importer(source: &std::path::Path, dossier: &std::path::Path, par_dessus: bool, t: f64) -> Result<(String, f64, bool, f64), String> {
    let relatif = noyau::projets::importer(source, dossier).map_err(|e| e.0)?;
    let duree = etat::sonder_duree(&dossier.join(&relatif)).ok_or_else(|| format!("{} n'est pas une vidéo lisible", source.display()))?;
    Ok((relatif, duree, par_dessus, t))
}

/// Tout arrêt du programme s'écrit, avec l'endroit du code et la pile d'appels, dans
/// `~/.local/share/monteur/monteur2-plantages.log` (et sur la sortie d'erreur) : lancé depuis le
/// menu, rien d'autre n'en garderait trace.
fn noter_les_plantages() {
    let journal = chemin_fiches().with_file_name("monteur2-plantages.log");
    std::panic::set_hook(Box::new(move |info| {
        let pile = std::backtrace::Backtrace::force_capture();
        let texte = format!(
            "\n=== {} — Monteur 2 {} ===\n{info}\n{pile}\n",
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()),
            env!("CARGO_PKG_VERSION")
        );
        eprintln!("{texte}");
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&journal) {
            use std::io::Write;
            let _ = f.write_all(texte.as_bytes());
        }
    }));
}

fn main() {
    noter_les_plantages();
    // Un seul Monteur à la fois, le 1 ou le 2 (le même verrou). Le deuxième fait venir la fenêtre du premier, ou
    // dit qu'il est ouvert : sans rien à l'écran, il passait pour planté (deja_ouvert.rs).
    let chemin_verrou = chemin_fiches().with_file_name("monteur.verrou");
    let _verrou = match noyau::verrou::Verrou::prendre(&chemin_verrou) {
        Ok(v) => v,
        Err(_) => {
            deja_ouvert::signaler(noyau::verrou::numero(&chemin_verrou));
            std::process::exit(1);
        }
    };
    // LE PILOTE GRAPHIQUE SOUS WINDOWS (23/11/2026, PC de l'atelier, Iris Pro 580, pilote Intel de 2020) : le Monteur
    // demandait toutes les interfaces à la fois, Vulkan compris, et le seul fait d'interroger le Vulkan d'Intel le
    // faisait planter dans igvk64.dll (0xc0000005) avant la première image — VerdierCAM-Diagnostic y bute aussi. Sous
    // Windows, DirectX 12 seul : tout Windows 10 ou 11 l'a. WGPU_BACKEND (vulkan, dx12, gl…) le change pour un essai.
    let mut graphisme = WgpuConfig::from_preset(WgpuPreset::HighPerformance);
    if cfg!(windows) {
        graphisme.backends = wgpu::Backends::DX12;
    }
    graphisme.backends = graphisme.backends.with_env();
    let config = AppConfig {
        window_title: deja_ouvert::TITRE.to_string(),
        window_size: (1640.0, 1000.0),
        present_mode: wgpu::PresentMode::Fifo,
        clear_color: charte::c(charte::BG_CANVAS),
        wgpu: graphisme,
        docking: DockingConfig::application_managed(),
        ini_filename: None,
        redraw: RedrawMode::Poll,
        ..Default::default()
    };
    if let Err(e) = run(config, Monteur::new()) {
        let texte = format!("le Monteur 2 s'arrête : {e}");
        eprintln!("{texte}");
        let journal = chemin_fiches().with_file_name("monteur2-plantages.log");
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(journal) {
            use std::io::Write;
            let _ = writeln!(f, "\n=== {texte}");
        }
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// LA FERMETURE NE RELANCE PAS LA FILE (point 1, relecture du 11/12/2026) : une file de deux rendus, le
    /// premier en cours ; la fermeture est demandée (comme le ferait `event`). Tant qu'elle l'est, le second
    /// ne doit jamais partir, même une fois le premier fini. Sabotage : ignorer `fermeture_apres_rendu` dans
    /// `file_arretee` (ou dans `prochain_a_lancer`) fait échouer la deuxième assertion (le second rendu
    /// partirait tout seul, et la fenêtre resterait grise à l'attendre).
    #[test]
    fn la_fermeture_empeche_le_rendu_suivant_de_partir() {
        let en_attente = [false, true]; // le premier EnCours, le second Attente
        // Sans fermeture demandée : le second est bien le prochain à lancer une fois le premier libre.
        assert_eq!(prochain_a_lancer(&en_attente, false, false, false), Some(1));
        // La fermeture a été demandée (le premier a fini, mais `fermeture_apres_rendu` reste vrai) : rien ne part.
        assert_eq!(prochain_a_lancer(&en_attente, false, false, true), None, "fermeture demandée : la file n'enchaîne pas");
    }

    /// LA DEMANDE DE JOURNAL (idée 1) : la réponse se dit dès qu'un journal paraît ; muet au bout de 3 s, l'avertissement
    /// d'avant revient.
    #[test]
    fn la_reponse_a_la_demande() {
        assert_eq!(reponse_demande(false, Duration::from_millis(500)), None);
        assert_eq!(reponse_demande(true, Duration::from_millis(500)), Some(true));
        assert_eq!(reponse_demande(true, Duration::from_secs(10)), Some(true));
        assert_eq!(reponse_demande(false, ATTENTE_DEMANDE_JOURNAL), Some(false));
    }

    /// LA DEMANDE DE JOURNAL, AVEC UN FAUX VERDIERCAM (idée 1, étape B) : un script qui lit la demande comme le vrai
    /// (la première ligne, plusieurs fois par seconde), ouvre un journal dans le dossier demandé, et le ferme par « fin »
    /// quand la demande disparaît. Le Monteur dit « gestes notés » ; à l'arrêt, la demande est retirée et le journal
    /// fermé. Sans VerdierCAM qui réponde, l'avertissement d'avant au bout de 3 s, et la demande retirée.
    #[cfg(unix)]
    #[test]
    fn la_demande_avec_un_faux_verdiercam() {
        let d = std::env::temp_dir().join(format!("monteur-faux-vcam-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let demande = d.join("demande");
        // SAFETY : ce seul contrôle de l'appli touche VCAM_DEMANDE_JOURNAL.
        unsafe { std::env::set_var("VCAM_DEMANDE_JOURNAL", &demande) };
        let script = d.join("faux-verdiercam.sh");
        std::fs::write(
            &script,
            r#"demande="$1"; journal=""
for i in $(seq 200); do
  if [ -z "$journal" ] && [ -s "$demande" ]; then
    dossier=$(head -n 1 "$demande"); journal="$dossier/gestes 2026-12-07 10-00-00.jsonl"
    printf '{"type":"entete","format":1}\n' > "$journal"
  elif [ -n "$journal" ] && [ ! -e "$demande" ]; then
    printf '{"type":"fin"}\n' >> "$journal"; exit 0
  fi
  sleep 0.05
done
exit 1
"#,
        )
        .unwrap();
        let mut faux = std::process::Command::new("sh").arg(&script).arg(&demande).spawn().unwrap();
        let gestes = d.join("gestes");
        let mut dj = DemandeJournal::poser(&gestes, None).unwrap();
        let mut reponse = None;
        let attente = std::time::Instant::now();
        while reponse.is_none() && attente.elapsed() < Duration::from_secs(5) {
            reponse = dj.suivre();
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(reponse, Some(true), "gestes notés ✓");
        assert!(attente.elapsed() < ATTENTE_DEMANDE_JOURNAL, "répondu avant les 3 s");
        assert_eq!(dj.suivre(), None, "dit une seule fois");
        assert!(demande.exists(), "la demande reste pendant la prise");
        dj.finir();
        assert!(!demande.exists(), "la demande retirée à l'arrêt");
        assert!(faux.wait().unwrap().success(), "le faux VerdierCAM n'a pas vu la demande retirée");
        let journal = std::fs::read_to_string(gestes.join("gestes 2026-12-07 10-00-00.jsonl")).unwrap();
        assert!(journal.ends_with("{\"type\":\"fin\"}\n"), "{journal}");

        // Personne ne répond : l'avertissement d'avant au bout de 3 s, la demande retirée.
        let mut dj = DemandeJournal::poser(&d.join("gestes muets"), None).unwrap();
        let mut reponse = None;
        while reponse.is_none() {
            reponse = dj.suivre();
            std::thread::sleep(Duration::from_millis(50));
        }
        assert_eq!(reponse, Some(false));
        assert!(!demande.exists(), "une demande sans réponse ne reste pas");
        unsafe { std::env::remove_var("VCAM_DEMANDE_JOURNAL") };
        let _ = std::fs::remove_dir_all(&d);
    }

    /// UN SEUL BOUTON FILMER (idée 3) : la ligne dit le bon cas ; et depuis le 10/12/2026, ce qui va être filmé, la
    /// fenêtre seule ou l'écran entier (`docs/chantiers/fenetre-ou-ecran.md`).
    #[test]
    fn la_ligne_de_filmer_dit_le_bon_cas() {
        let d = |ouvert, ecrans, trouve| Devine { ouvert, instances: 1, ecrans, trouve, fenetre_gardee: true };
        let (e, f) = (ce_qui_est_filme(false), ce_qui_est_filme(true));
        if cfg!(windows) {
            assert_eq!((e, f), ("sa fenêtre", "sa fenêtre"));
        } else {
            assert_eq!((e, f), ("son écran entier", "sa fenêtre seule"));
        }
        assert_eq!(ligne_filmer(d(Some(true), 1, true), false), format!("VerdierCAM ouvert : {e}, gestes notés"));
        assert_eq!(ligne_filmer(d(Some(false), 1, true), false), format!("VerdierCAM ouvert : {e}, on lui demande ses gestes"));
        assert_eq!(ligne_filmer(d(None, 1, true), false), format!("VerdierCAM lancé et filmé : {e}"));
        assert_eq!(ligne_filmer(d(None, 2, true), false), format!("VerdierCAM lancé et filmé : {e} · 2 écrans : la vidéo suivra ta souris"));
        assert_eq!(ligne_filmer(d(Some(true), 2, true), false), format!("VerdierCAM ouvert : {e}, gestes notés · 2 écrans : la vidéo suivra ta souris"));
        assert!(ligne_filmer(d(None, 1, false), false).starts_with("VerdierCAM introuvable"));
        // Fenêtre seule : deux écrans n'y changent rien, la fenêtre suffit.
        assert_eq!(ligne_filmer(d(Some(true), 1, true), true), format!("VerdierCAM ouvert : {f}, gestes notés"));
        assert_eq!(ligne_filmer(d(Some(true), 2, true), true), format!("VerdierCAM ouvert : {f}, gestes notés"));
        assert_eq!(ligne_filmer(d(None, 2, true), true), format!("VerdierCAM lancé et filmé : {f}"));
        // Sa fenêtre pas encore gardée par le portail : KDE la demandera une fois (sous Linux).
        let premiere = ligne_filmer(Devine { fenetre_gardee: false, ..d(None, 1, true) }, true);
        assert_eq!(premiere.contains("la première fois, KDE demande quelle fenêtre"), !cfg!(windows), "{premiere}");
        assert!(!ligne_filmer(Devine { fenetre_gardee: false, ..d(None, 1, true) }, false).contains("KDE"));
        // Plusieurs VerdierCAM ouverts (10/12/2026) : en fenêtre seule, la ligne prévient que KDE demandera lequel ;
        // l'écran entier n'en dit rien.
        let trois = Devine { instances: 3, ..d(Some(true), 1, true) };
        assert_eq!(ligne_filmer(trois, true).starts_with("3 VerdierCAM ouverts : au clic, KDE demandera lequel filmer"), !cfg!(windows), "{}", ligne_filmer(trois, true));
        assert_eq!(ligne_filmer(trois, false), format!("VerdierCAM ouvert : {e}, gestes notés"));
    }

    /// Plusieurs VerdierCAM (10/12/2026) : le message dit lequel choisir par son titre, ou pourquoi on ne peut pas.
    #[test]
    #[cfg(not(windows))]
    fn le_message_dit_quel_verdiercam_choisir() {
        let choix = |titre: Option<&str>, meme_titre| capture::Choix { nombre: 3, titre: titre.map(str::to_string), meme_titre };
        let m = |c| message_filmer_verdiercam(&capture::Filme::Fenetre { monteur_oublie: false, choix: Some(c) }, true, false);
        assert_eq!(m(choix(Some("porte.vcam — VerdierCAM"), false)), "3 VerdierCAM sont ouverts : KDE va demander lequel filmer. Choisis « porte.vcam — VerdierCAM » : c'est celui où tu travailles.");
        assert!(m(choix(Some("VerdierCAM"), true)).contains("la boîte de KDE ne les distingue pas"));
        assert!(m(choix(None, false)).contains("Choisis celui où tu travailles"));
        // Un seul VerdierCAM : le message d'avant.
        assert!(message_filmer_verdiercam(&capture::Filme::Fenetre { monteur_oublie: false, choix: None }, true, false).starts_with("On filme la fenêtre de VerdierCAM seule"));
    }

    /// L'image figée filmée par le portail : la fenêtre gardée est oubliée, la boîte de KDE la redemandera ; l'écran
    /// filmé par son nom n'a pas de jeton à oublier.
    #[test]
    #[cfg(not(windows))]
    fn l_image_figee_fait_rechoisir_la_fenetre() {
        let jeton = std::env::temp_dir().join(format!("monteur-figee-jeton-{}", std::process::id()));
        std::fs::write(&jeton, "jeton").unwrap();
        assert_eq!(quand_l_image_est_figee(false, &jeton), MESSAGE_IMAGE_FIGEE_ECRAN);
        let garde = jeton.exists();
        assert_eq!(quand_l_image_est_figee(true, &jeton), MESSAGE_IMAGE_FIGEE);
        let oublie = !jeton.exists();
        let _ = std::fs::remove_file(&jeton);
        assert!(garde, "l'écran entier : le jeton reste");
        assert!(oublie, "la fenêtre seule figée : le jeton est oublié");
    }
}

//! Ce qui change d'un système à l'autre : les dossiers, les programmes qu'on lance et la façon de
//! les lancer. Sous Linux, les données restent celles du Monteur 1 (`~/.local/share/monteur`,
//! `XDG_DATA_HOME` compris) et les vidéos sont sous `~/VerdierCAM/Vidéos` depuis le 10/12/2026
//! (`videos_verdiercam`) ; sous Windows, ceux que Windows donne (AppData, le dossier Vidéos de
//! l'utilisateur).
//!
//! Tout programme se lance par [`commande`] : sous Windows, sans elle, chaque ffmpeg ouvrirait sa
//! fenêtre noire de console.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;

pub fn maison() -> PathBuf {
    dirs::home_dir().unwrap_or_default()
}

/// Le dossier Vidéos de l'utilisateur : `XDG_VIDEOS_DIR` sous Linux (`~/Vidéos` s'il n'est pas
/// dit), le dossier Vidéos sous Windows.
pub fn videos() -> PathBuf {
    dirs::video_dir().unwrap_or_else(|| maison().join("Vidéos"))
}

/// LES DOSSIERS DE VERDIERCAM (10/12/2026, `dossiers_verdiercam`) : sous Linux, les vidéos du Monteur sont rangées
/// sous `~/VerdierCAM/Vidéos` ; sous Windows, rien ne change : le dossier Vidéos.
pub fn videos_verdiercam() -> PathBuf {
    if cfg!(windows) { videos() } else { maison().join("VerdierCAM").join("Vidéos") }
}

/// Les données des programmes : `XDG_DATA_HOME` ou `~/.local/share` sous Linux, AppData sous Windows.
pub fn dossier_donnees() -> PathBuf {
    dirs::data_dir().unwrap_or_else(|| maison().join(".local/share"))
}

/// Les fichiers du Monteur lui-même : fiches, réglages de la voix, gestes, verrou, plantages.
pub fn donnees() -> PathBuf {
    dossier_donnees().join("monteur")
}

/// Le fichier d'un programme : `ffmpeg.exe` sous Windows, `ffmpeg` ailleurs.
fn fichier_programme(nom: &OsStr) -> std::ffi::OsString {
    let mut f = nom.to_os_string();
    f.push(std::env::consts::EXE_SUFFIX);
    f
}

/// Un programme posé à côté du Monteur, comme le paquet les livrera (ffmpeg, whisper…). `None`
/// pour un chemin : il se lance tel quel.
fn a_cote_du_monteur(nom: &OsStr) -> Option<PathBuf> {
    if Path::new(nom).components().count() != 1 {
        return None;
    }
    let p = std::env::current_exe().ok()?.parent()?.join(fichier_programme(nom));
    p.is_file().then_some(p)
}

/// Où est le programme `nom` : à côté du Monteur d'abord, puis dans le PATH.
pub fn trouver_programme(nom: &str) -> Option<PathBuf> {
    let nom = OsStr::new(nom);
    if let Some(p) = a_cote_du_monteur(nom) {
        return Some(p);
    }
    let fichier = fichier_programme(nom);
    std::env::var_os("PATH").and_then(|p| std::env::split_paths(&p).map(|d| d.join(&fichier)).find(|p| p.is_file()))
}

/// La commande qui lance `programme`, celui posé à côté du Monteur s'il y est. Sous Windows, sans
/// fenêtre de console.
pub fn commande(programme: impl AsRef<OsStr>) -> Command {
    let programme = programme.as_ref();
    #[allow(unused_mut)]
    let mut c = match a_cote_du_monteur(programme) {
        Some(p) => Command::new(p),
        None => Command::new(programme),
    };
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        c.creation_flags(CREATE_NO_WINDOW);
    }
    c
}

/// Où le Monteur note le VerdierCAM choisi à la main, quand il ne l'a pas trouvé seul.
pub fn chemin_verdiercam_choisi() -> PathBuf {
    donnees().join("verdiercam")
}

/// Le programme VerdierCAM, existant ou non : `MONTEUR_VERDIERCAM`, sinon celui choisi à la main,
/// sinon à côté du Monteur, sinon (sous Linux) `~/VerdierCAM/programmes/VerdierCAM.AppImage`.
pub fn verdiercam() -> PathBuf {
    if let Some(p) = std::env::var_os("MONTEUR_VERDIERCAM") {
        return p.into();
    }
    let choisi = std::fs::read_to_string(chemin_verdiercam_choisi()).ok().map(|t| PathBuf::from(t.trim())).filter(|p| !p.as_os_str().is_empty());
    let nom = if cfg!(windows) { "VerdierCAM.exe" } else { "VerdierCAM.AppImage" };
    let a_cote = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join(nom)));
    let defaut = if cfg!(windows) { a_cote.clone().unwrap_or_else(|| PathBuf::from(nom)) } else { maison().join("VerdierCAM/programmes").join(nom) };
    choisi.into_iter().chain(a_cote).find(|p| p.is_file()).unwrap_or(defaut)
}

/// LE JOURNAL SUR DEMANDE (07/12/2026, `docs/quinze-idees.md`, idée 1 ; Christophe : « on va prendre tout ce qu'il
/// propose »). Le gnome a été filmé 30 min sans gestes : VerdierCAM était déjà ouvert, et `VCAM_JOURNAL_VIDEO` ne se
/// pose qu'au lancement. Le Monteur pose donc une DEMANDE, un petit fichier dont la première ligne est le dossier des
/// gestes ; un VerdierCAM ouvert le lit chaque seconde, ouvre un journal neuf, et le ferme quand la demande disparaît
/// (`src/app/JournalVideo.h` de VerdierCAM). Le fichier : `VCAM_DEMANDE_JOURNAL` si elle est posée (les essais), sinon
/// `verdiercam-journal-video` dans `$XDG_RUNTIME_DIR` (le dossier temporaire sous Windows, ou sans lui) : le même
/// chemin des deux côtés.
pub fn chemin_demande_journal() -> PathBuf {
    if let Some(c) = std::env::var_os("VCAM_DEMANDE_JOURNAL").filter(|c| !c.is_empty()) {
        return PathBuf::from(c);
    }
    let dossier = if cfg!(windows) { None } else { std::env::var_os("XDG_RUNTIME_DIR").filter(|d| !d.is_empty()) };
    dossier.map_or_else(std::env::temp_dir, PathBuf::from).join("verdiercam-journal-video")
}

/// Le texte de la demande. La première ligne : le dossier des gestes. Puis `monteur <pid>` : VerdierCAM ignore une
/// demande dont le Monteur n'est plus ouvert (tué pendant une prise, elle restait et faisait noter toute la séance ;
/// relecture de la 1.2.52, m6). Et `verdiercam <pid>` quand on sait lequel est filmé : lui seul répond (deux VerdierCAM
/// ouverts écrivaient dans le même fichier, M6).
pub fn texte_demande_journal(gestes: &Path, monteur: u32, verdiercam: Option<u32>) -> String {
    let mut t = format!("{}\nmonteur {monteur}\n", gestes.display());
    if let Some(v) = verdiercam {
        t.push_str(&format!("verdiercam {v}\n"));
    }
    t
}

/// Pose la demande : VerdierCAM (celui de `verdiercam`, s'il est connu) écrira ses gestes dans `gestes`. Le fichier
/// est créé neuf, jamais à travers un lien symbolique posé à sa place (sans `XDG_RUNTIME_DIR`, il est dans le dossier
/// temporaire commun ; relecture de la 1.2.52, m5) ; s'il ne peut pas l'être, la demande n'est pas posée.
pub fn poser_demande_journal(gestes: &Path, verdiercam: Option<u32>) -> std::io::Result<()> {
    use std::io::Write;
    let _ = std::fs::create_dir_all(gestes);
    let chemin = chemin_demande_journal();
    let _ = std::fs::remove_file(&chemin);
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
    o.open(&chemin)?.write_all(texte_demande_journal(gestes, std::process::id(), verdiercam).as_bytes())
}

/// Retire la demande (la prise finie, ou une demande oubliée au lancement) : VerdierCAM ferme son journal.
pub fn retirer_demande_journal() {
    let _ = std::fs::remove_file(chemin_demande_journal());
}

/// Un journal `gestes *.jsonl` écrit dans `gestes` depuis `depuis` : VerdierCAM a répondu à la demande.
pub fn journal_apparu(gestes: &Path, depuis: std::time::SystemTime) -> bool {
    let Ok(entrees) = std::fs::read_dir(gestes) else { return false };
    entrees.flatten().any(|e| {
        let nom = e.file_name().to_string_lossy().into_owned();
        nom.starts_with("gestes ")
            && nom.ends_with(".jsonl")
            && e.metadata().and_then(|m| m.modified()).is_ok_and(|t| t >= depuis)
    })
}

/// Un VerdierCAM trouvé ouvert : note-t-il ses gestes, et son pid quand on sait lequel c'est.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VerdierCamOuvert {
    pub note: bool,
    /// Celui qui note ses gestes, ou le seul ouvert ; `None` quand plusieurs ne notent rien (la demande va alors à tous,
    /// chacun écrit dans son fichier).
    pub pid: Option<u32>,
    /// Combien de VerdierCAM sont ouverts. Plusieurs : la fenêtre seule ne sait pas lequel filmer (10/12/2026,
    /// `docs/chantiers/fenetre-ou-ecran.md`).
    pub nombre: usize,
}

/// UN VERDIERCAM DÉJÀ OUVERT (25/11/2026). Filmer VerdierCAM le relançait toujours, et Christophe, qui l'a souvent
/// ouvert avec un travail dedans, repartait de zéro. `Some(vrai)` : un VerdierCAM ouvert note ses gestes dans
/// `gestes` (lancé par le Monteur, `VCAM_JOURNAL_VIDEO` le dit dans son environnement) ; `Some(faux)` : ouvert sans
/// journal ; `None` : pas de VerdierCAM. Les captures d'essai (`--capture`, sans fenêtre) ne comptent pas. Lu dans
/// `/proc`, sous Linux ; sous Windows, c'est la fenêtre de VerdierCAM qui le dit (capture_windows.rs).
#[cfg(target_os = "linux")]
pub fn verdiercam_ouvert(gestes: &Path) -> Option<VerdierCamOuvert> {
    verdiercam_ouvert_dans(Path::new("/proc"), gestes)
}

/// Les pid des VerdierCAM ouverts (les captures d'essai mises à part).
#[cfg(target_os = "linux")]
pub fn pids_verdiercam(gestes: &Path) -> Vec<u32> {
    verdiercams_dans(Path::new("/proc"), gestes).into_iter().map(|(pid, _)| pid).collect()
}

/// LE VERDIERCAM SUIVI, PARMI PLUSIEURS (10/12/2026, Christophe : « il y avait plusieurs sessions du logiciel
/// VerdierCAM et j'ai pris la mauvaise ») : celui dont le journal de gestes (`gestes … pid<pid>.jsonl`) a été écrit en
/// dernier, là où l'on vient de travailler ; aucun journal : `None`.
pub fn verdiercam_suivi(gestes: &Path, pids: &[u32]) -> Option<u32> {
    std::fs::read_dir(gestes)
        .ok()?
        .filter_map(Result::ok)
        .filter_map(|e| {
            let nom = e.file_name().to_string_lossy().into_owned();
            let pid: u32 = nom.strip_prefix("gestes ")?.strip_suffix(".jsonl")?.rsplit_once(" pid")?.1.parse().ok()?;
            pids.contains(&pid).then_some((e.metadata().ok()?.modified().ok()?, pid))
        })
        .max()
        .map(|(_, pid)| pid)
}

#[cfg(target_os = "linux")]
fn verdiercam_ouvert_dans(proc: &Path, gestes: &Path) -> Option<VerdierCamOuvert> {
    let trouves = verdiercams_dans(proc, gestes);
    if trouves.is_empty() {
        return None;
    }
    let notant = trouves.iter().find(|t| t.1).map(|t| t.0);
    let seul = (trouves.len() == 1).then(|| trouves[0].0);
    Some(VerdierCamOuvert { note: notant.is_some(), pid: notant.or(seul), nombre: trouves.len() })
}

/// (pid, note ses gestes dans `gestes`) de chaque VerdierCAM ouvert, lu dans `proc`.
#[cfg(target_os = "linux")]
fn verdiercams_dans(proc: &Path, gestes: &Path) -> Vec<(u32, bool)> {
    use std::os::unix::ffi::OsStrExt;
    let mut trouves: Vec<(u32, bool)> = Vec::new();
    let Ok(entrees) = std::fs::read_dir(proc) else { return trouves };
    for entree in entrees.flatten() {
        if !entree.file_name().as_bytes().iter().all(u8::is_ascii_digit) {
            continue;
        }
        // Le programme de l'AppImage comme celui d'une construction : `verdiercam` (« (deleted) » s'il a été
        // reconstruit depuis). Un processus d'un autre utilisateur ne se lit pas : sauté.
        let Ok(exe) = std::fs::read_link(entree.path().join("exe")) else { continue };
        let nom = exe.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if nom.trim_end_matches(" (deleted)") != "verdiercam" {
            continue;
        }
        let morceaux = |fichier: &str| std::fs::read(entree.path().join(fichier)).unwrap_or_default();
        if morceaux("cmdline").split(|o| *o == 0).any(|a| a == b"--capture") {
            continue;
        }
        let note = morceaux("environ")
            .split(|o| *o == 0)
            .any(|v| v.strip_prefix(b"VCAM_JOURNAL_VIDEO=").is_some_and(|d| Path::new(OsStr::from_bytes(d)) == gestes));
        if let Some(pid) = entree.file_name().to_str().and_then(|p| p.parse().ok()) {
            trouves.push((pid, note));
        }
    }
    trouves.sort();
    trouves
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_demande_se_pose_se_lit_et_se_retire() {
        let d = std::env::temp_dir().join(format!("monteur-demande-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        // SAFETY : ce seul test du crate touche VCAM_DEMANDE_JOURNAL.
        unsafe { std::env::set_var("VCAM_DEMANDE_JOURNAL", d.join("demande")) };
        assert_eq!(chemin_demande_journal(), d.join("demande"));
        let gestes = d.join("gestes à moi");
        let avant = std::time::SystemTime::now() - std::time::Duration::from_secs(1);
        // Un lien posé à la place de la demande (relecture de la 1.2.52, m5) : jamais suivi, le fichier visé reste.
        std::fs::write(d.join("victime"), "précieux").unwrap();
        std::os::unix::fs::symlink(d.join("victime"), d.join("demande")).unwrap();
        poser_demande_journal(&gestes, Some(4242)).unwrap();
        assert_eq!(std::fs::read_to_string(d.join("victime")).unwrap(), "précieux", "le lien a été suivi");
        assert!(!d.join("demande").is_symlink());
        // Telle que VerdierCAM la lit : le dossier, le Monteur qui la pose, le VerdierCAM visé (M6 et m6).
        assert_eq!(
            std::fs::read_to_string(d.join("demande")).unwrap(),
            format!("{}\nmonteur {}\nverdiercam 4242\n", gestes.display(), std::process::id())
        );
        assert_eq!(texte_demande_journal(Path::new("/g"), 7, None), "/g\nmonteur 7\n", "sans VerdierCAM connu, tous répondent");
        assert!(!journal_apparu(&gestes, avant), "pas encore de journal");
        std::fs::write(gestes.join("notes.txt"), "").unwrap();
        std::fs::write(gestes.join("gestes 2026-12-07 09-00-00.jsonl"), "{}").unwrap();
        assert!(journal_apparu(&gestes, avant));
        assert!(!journal_apparu(&gestes, std::time::SystemTime::now() + std::time::Duration::from_secs(60)), "un vieux journal ne compte pas");
        retirer_demande_journal();
        assert!(!d.join("demande").exists());

        // Un faux VerdierCAM, qui lit la demande comme le vrai (la première ligne ; ici toutes les 50 ms) : il ouvre un
        // journal dans le dossier demandé, et le ferme par « fin » quand la demande disparaît.
        let demande = d.join("demande");
        let faux = std::thread::spawn(move || {
            let debut = std::time::Instant::now();
            let mut ouvert: Option<PathBuf> = None;
            while debut.elapsed() < std::time::Duration::from_secs(10) {
                let lue = std::fs::read_to_string(&demande).ok().and_then(|t| t.lines().next().map(str::to_owned)).filter(|l| !l.is_empty());
                match (lue, &ouvert) {
                    (Some(dossier), None) => {
                        let f = Path::new(&dossier).join("gestes 2026-12-07 10-00-00.jsonl");
                        std::fs::write(&f, "{\"type\":\"entete\",\"format\":1}\n").unwrap();
                        ouvert = Some(f);
                    }
                    (None, Some(f)) => {
                        let t = std::fs::read_to_string(f).unwrap();
                        std::fs::write(f, t + "{\"type\":\"fin\"}\n").unwrap();
                        return true;
                    }
                    _ => {}
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            false
        });
        let gestes = d.join("gestes neufs");
        let avant = std::time::SystemTime::now() - std::time::Duration::from_secs(1);
        poser_demande_journal(&gestes, None).unwrap();
        let attente = std::time::Instant::now();
        while !journal_apparu(&gestes, avant) {
            assert!(attente.elapsed() < std::time::Duration::from_secs(3), "le faux VerdierCAM n'a pas répondu");
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        retirer_demande_journal();
        assert!(faux.join().unwrap(), "la demande retirée n'a pas fermé le journal");
        let journal = std::fs::read_to_string(gestes.join("gestes 2026-12-07 10-00-00.jsonl")).unwrap();
        assert!(journal.ends_with("{\"type\":\"fin\"}\n"), "{journal}");
        unsafe { std::env::remove_var("VCAM_DEMANDE_JOURNAL") };
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn un_chemin_se_lance_tel_quel() {
        assert_eq!(a_cote_du_monteur(OsStr::new("/usr/bin/ffmpeg")), None);
        assert_eq!(a_cote_du_monteur(OsStr::new("dossier/ffmpeg")), None);
        // Rien de ce nom à côté du programme de contrôle.
        assert_eq!(a_cote_du_monteur(OsStr::new("programme-qui-n-existe-pas")), None);
        assert_eq!(commande("programme-qui-n-existe-pas").get_program(), "programme-qui-n-existe-pas");
    }

    #[test]
    fn programme_trouve_dans_le_path() {
        let d = std::env::temp_dir().join(format!("monteur-systeme-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join(fichier_programme(OsStr::new("faux-ffmpeg")));
        std::fs::write(&f, "").unwrap();
        let avant = std::env::var_os("PATH").unwrap_or_default();
        let chemins: Vec<PathBuf> = std::iter::once(d.clone()).chain(std::env::split_paths(&avant)).collect();
        // SAFETY : aucun autre contrôle de ce module ne lit PATH, et celui-ci le remet.
        unsafe { std::env::set_var("PATH", std::env::join_paths(chemins).unwrap()) };
        let trouve = trouver_programme("faux-ffmpeg");
        unsafe { std::env::set_var("PATH", &avant) };
        let _ = std::fs::remove_dir_all(&d);
        assert_eq!(trouve, Some(f));
        assert_eq!(trouver_programme("programme-qui-n-existe-pas"), None);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn sous_linux_les_chemins_du_monteur_1() {
        // `XDG_DATA_HOME` posé (voir-fenetre.sh) ou non, c'est là que le Monteur 1 écrit.
        let attendu = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| maison().join(".local/share"));
        assert_eq!(donnees(), attendu.join("monteur"));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn verdiercam_ouvert_lu_dans_proc() {
        let d = std::env::temp_dir().join(format!("monteur-proc-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let gestes = Path::new("/maison/.local/share/monteur/gestes");
        let processus = |pid: &str, exe: &str, args: &[u8], env: &[u8]| {
            let p = d.join(pid);
            std::fs::create_dir_all(&p).unwrap();
            std::os::unix::fs::symlink(exe, p.join("exe")).unwrap();
            std::fs::write(p.join("cmdline"), args).unwrap();
            std::fs::write(p.join("environ"), env).unwrap();
        };
        processus("12", "/usr/bin/bash", b"bash\0", b"VCAM_JOURNAL_VIDEO=/maison/.local/share/monteur/gestes\0");
        processus("13", "/build/src/app/verdiercam", b"verdiercam\0--capture\0x.png\0", b"");
        std::fs::create_dir_all(d.join("self")).unwrap();
        assert_eq!(verdiercam_ouvert_dans(&d, gestes), None, "ni un autre programme, ni une capture d'essai");
        processus("14", "/tmp/.mount_Verdi/usr/bin/verdiercam", b"verdiercam\0", b"HOME=/maison\0");
        let ouvert = |note, pid, nombre| Some(VerdierCamOuvert { note, pid, nombre });
        assert_eq!(verdiercam_ouvert_dans(&d, gestes), ouvert(false, Some(14), 1), "ouvert à la main : pas de journal ; le seul, visé");
        processus("16", "/opt/verdiercam", b"verdiercam\0", b"");
        assert_eq!(verdiercam_ouvert_dans(&d, gestes), ouvert(false, None, 2), "deux à la main : on ne sait pas lequel");
        processus("15", "/build/src/app/verdiercam (deleted)", b"verdiercam\0", b"HOME=/maison\0VCAM_JOURNAL_VIDEO=/maison/.local/share/monteur/gestes\0");
        assert_eq!(verdiercam_ouvert_dans(&d, gestes), ouvert(true, Some(15), 3), "lancé par le Monteur : ses gestes sont notés ; trois comptés");
        assert_eq!(verdiercams_dans(&d, gestes).iter().map(|v| v.0).collect::<Vec<_>>(), [14, 15, 16]);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Parmi plusieurs VerdierCAM, le suivi est celui dont le journal a été écrit en dernier ; un journal d'un VerdierCAM
    /// fermé ne compte pas.
    #[test]
    fn le_verdiercam_suivi_a_ecrit_en_dernier() {
        let d = std::env::temp_dir().join(format!("monteur-suivi-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let ecrire = |nom: &str, il_y_a: u64| {
            let f = std::fs::File::create(d.join(nom)).unwrap();
            f.set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(il_y_a)).unwrap();
        };
        ecrire("gestes 2026-12-10 16-11-33 pid2198821.jsonl", 3000);
        ecrire("gestes 2026-12-10 16-34-27 pid2531505.jsonl", 10);
        ecrire("gestes 2026-12-10 16-16-18 pid2274165.jsonl", 600);
        ecrire("gestes 2026-12-10 17-00-00 pid999.jsonl", 1);
        ecrire("gestes 2026-12-10 17-02-03 VerdierCAM.jsonl", 0);
        let ouverts = [2198821, 2274165, 2531505];
        assert_eq!(verdiercam_suivi(&d, &ouverts), Some(2531505), "le dernier écrit parmi les ouverts");
        assert_eq!(verdiercam_suivi(&d, &[2198821, 2274165]), Some(2274165));
        assert_eq!(verdiercam_suivi(&d, &[7]), None);
        let _ = std::fs::remove_dir_all(&d);
    }
}

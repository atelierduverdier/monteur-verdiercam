//! OÙ EST LA FENÊTRE DE VERDIERCAM, ET LA SOURIS (07/12/2026, `docs/quinze-idees.md`, idées 2 et 16). Sous Wayland,
//! un programme ne connaît pas la place des fenêtres des autres : seul KWin la sait. Le Monteur lui confie un petit
//! script (comme `deja_ouvert.rs`), qui cherche la fenêtre principale de VerdierCAM et rappelle le Monteur par D-Bus
//! avec sa place, son écran, l'échelle de cet écran, et la souris (`noyau::ecrans::Releve`, en JSON).
//!
//! Au clic sur Filmer, un relevé dit quel écran filmer : l'écran entier, par son nom (le navigateur passé devant se
//! voit). Pendant la prise, `SuiviPlace` en fait un toutes les
//! demi-secondes et les note à côté de la prise (`place <prise>.jsonl`) : les gestes y sont décalés de la place de la
//! fenêtre, et avec deux écrans la vidéo suit la souris même hors de VerdierCAM.
//! Sans KWin, ou sans fenêtre de VerdierCAM : `None`, et le Monteur passe par le portail comme avant.
//! `MONTEUR2_PLACE` (les contrôles) : un fichier dont le texte tient lieu de réponse de KWin.

use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::thread::JoinHandle;
use std::time::Duration;

use noyau::ecrans::Releve;

const CHEMIN: &str = "/fr/atelierduverdier/Monteur/Place";
const INTERFACE: &str = "fr.atelierduverdier.Monteur.Place";
/// Un relevé toutes les demi-secondes pendant la prise.
pub const PAS: Duration = Duration::from_millis(500);

/// Ce que le script de KWin appelle.
struct Recepteur {
    envoi: mpsc::Sender<String>,
}

#[zbus::interface(name = "fr.atelierduverdier.Monteur.Place")]
impl Recepteur {
    fn place(&self, texte: String) {
        let _ = self.envoi.send(texte);
    }
}

/// Le script : la première fenêtre normale de VerdierCAM (sa classe, pas son titre : celui du Monteur contient aussi
/// « VerdierCAM » ; et pas sa 3D à côté, titrée « … · VerdierCAM »), sa zone sans la barre de titre, en points du
/// bureau ; le processus et le titre de chacune, quand plusieurs VerdierCAM sont ouverts ; puis la souris et son écran.
fn script_kwin(bus: &str, nom: &str) -> String {
    format!(
        r#"const r = {{}};
r.verdiercams = [];
for (const w of workspace.windowList()) {{
    if (!w.normalWindow) continue;
    const classe = (w.resourceClass + " " + w.desktopFileName).toLowerCase();
    if (classe.indexOf("verdiercam") < 0 || classe.indexOf("monteur") >= 0) continue;
    if ((w.caption || "").indexOf(" · VerdierCAM") >= 0) continue;
    r.verdiercams.push([w.pid, w.caption || ""]);
    if (r.fenetre) continue;
    const g = w.clientGeometry;
    r.fenetre = [g.x, g.y, g.width, g.height];
    r.plein = !!w.fullScreen;
    const o = w.output;
    if (o) {{
        r.ecran = o.name;
        r.ecran_rect = [o.geometry.x, o.geometry.y, o.geometry.width, o.geometry.height];
        r.echelle = o.devicePixelRatio;
    }}
}}
const c = workspace.cursorPos;
r.souris = [c.x, c.y];
const so = workspace.screenAt(c);
if (so) r.ecran_souris = so.name;
r.ecrans = workspace.screens.map(s => [s.name, s.geometry.x, s.geometry.y, s.geometry.width, s.geometry.height]);
callDBus("{bus}", "{CHEMIN}", "{INTERFACE}", "Place", JSON.stringify(r));
callDBus("org.kde.KWin", "/Scripting", "org.kde.kwin.Scripting", "unloadScript", "{nom}");
"#
    )
}

/// Le temps de l'horloge murale, en secondes.
fn maintenant() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64())
}

/// Une connexion au bus, prête à recevoir les réponses du script.
struct Kwin {
    rt: tokio::runtime::Runtime,
    bus: zbus::Connection,
    recu: mpsc::Receiver<String>,
    unique: String,
    rang: u32,
}

impl Kwin {
    fn ouvrir() -> Result<Self, String> {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?;
        let (envoi, recu) = mpsc::channel();
        let bus = rt
            .block_on(async { zbus::connection::Builder::session()?.serve_at(CHEMIN, Recepteur { envoi })?.build().await })
            .map_err(|e| e.to_string())?;
        let unique = bus.unique_name().map(ToString::to_string).ok_or("pas de nom sur le bus")?;
        Ok(Self { rt, bus, recu, unique, rang: 0 })
    }

    /// Un relevé ; au plus `attente` pour la réponse.
    fn demander(&mut self, attente: Duration) -> Result<String, String> {
        const KWIN: &str = "org.kde.KWin";
        const SCRIPTS: &str = "org.kde.kwin.Scripting";
        let texte = |e: zbus::Error| e.to_string();
        self.rang += 1;
        let nom = format!("monteur-verdiercam-place-{}-{}", std::process::id(), self.rang);
        let chemin = std::env::temp_dir().join(format!("{nom}.js"));
        std::fs::write(&chemin, script_kwin(&self.unique, &nom)).map_err(|e| e.to_string())?;
        while self.recu.try_recv().is_ok() {} // une réponse en retard d'avant
        let chemin_texte = chemin.to_string_lossy().into_owned();
        let (bus, recu) = (&self.bus, &self.recu);
        let resultat = self.rt.block_on(async {
            let id: i32 = bus
                .call_method(Some(KWIN), "/Scripting", Some(SCRIPTS), "loadScript", &(chemin_texte.as_str(), nom.as_str()))
                .await
                .map_err(texte)?
                .body()
                .deserialize()
                .map_err(texte)?;
            bus.call_method(Some(KWIN), format!("/Scripting/Script{id}").as_str(), Some("org.kde.kwin.Script"), "run", &())
                .await
                .map_err(texte)?;
            let fin = std::time::Instant::now() + attente;
            while std::time::Instant::now() < fin {
                tokio::time::sleep(Duration::from_millis(20)).await;
                if let Ok(t) = recu.try_recv() {
                    return Ok(t);
                }
            }
            let _ = bus.call_method(Some(KWIN), "/Scripting", Some(SCRIPTS), "unloadScript", &(nom.as_str(),)).await;
            Err("KWin n'a pas répondu".to_string())
        });
        let _ = std::fs::remove_file(&chemin);
        resultat
    }
}

/// Le texte de KWin, ou celui de `MONTEUR2_PLACE` pour les contrôles.
fn faux_kwin() -> Option<Option<String>> {
    let f = std::env::var_os("MONTEUR2_PLACE")?;
    Some(std::fs::read_to_string(f).ok())
}

/// Un relevé, demandé à KWin ; au plus deux secondes d'attente.
pub fn releve() -> Option<Releve> {
    let texte = match faux_kwin() {
        Some(t) => t?,
        None => Kwin::ouvrir().and_then(|mut k| k.demander(Duration::from_secs(2))).inspect_err(|e| eprintln!("place de VerdierCAM : {e}")).ok()?,
    };
    Releve::lire(&texte, maintenant())
}

/// LES RELEVÉS PENDANT LA PRISE (idée 16) : un fil qui note, toutes les demi-secondes, la place de la fenêtre et de la
/// souris dans `fichier`, une ligne JSON par relevé ; `premier`, celui du clic, en tête. Sans KWin, le fichier garde
/// ce premier relevé seul (ou reste vide).
pub struct SuiviPlace {
    arret: Arc<AtomicBool>,
    fil: Option<JoinHandle<()>>,
    pub fichier: PathBuf,
}

impl SuiviPlace {
    pub fn lancer(fichier: PathBuf, premier: Option<Releve>) -> Self {
        let arret = Arc::new(AtomicBool::new(false));
        let (a, f) = (arret.clone(), fichier.clone());
        let fil = std::thread::spawn(move || {
            let Ok(mut sortie) = std::fs::OpenOptions::new().create(true).append(true).open(&f) else { return };
            if let Some(r) = premier {
                let _ = writeln!(sortie, "{}", r.ligne());
            }
            let mut kwin = if faux_kwin().is_some() { None } else { Kwin::ouvrir().inspect_err(|e| eprintln!("relevés de KWin : {e}")).ok() };
            if faux_kwin().is_none() && kwin.is_none() {
                return;
            }
            while !a.load(Ordering::Relaxed) {
                let debut = std::time::Instant::now();
                let heure = maintenant();
                let texte = match (&mut kwin, faux_kwin()) {
                    (_, Some(t)) => t,
                    (Some(k), None) => k.demander(Duration::from_millis(400)).ok(),
                    (None, None) => None,
                };
                if let Some(r) = texte.and_then(|t| Releve::lire(&t, heure)) {
                    let _ = writeln!(sortie, "{}", Releve { heure, ..r }.ligne());
                }
                if let Some(reste) = PAS.checked_sub(debut.elapsed()) {
                    std::thread::sleep(reste);
                }
            }
        });
        Self { arret, fil: Some(fil), fichier }
    }

    /// Le fil arrêté, le fichier complet.
    pub fn arreter(&mut self) {
        self.arret.store(true, Ordering::Relaxed);
        if let Some(f) = self.fil.take() {
            let _ = f.join();
        }
    }
}

impl Drop for SuiviPlace {
    fn drop(&mut self) {
        self.arreter();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_script_vise_verdiercam_et_rappelle_le_monteur() {
        let s = script_kwin(":1.42", "essai");
        assert!(s.contains(r#"callDBus(":1.42", "/fr/atelierduverdier/Monteur/Place", "fr.atelierduverdier.Monteur.Place", "Place", JSON.stringify(r))"#));
        assert!(s.contains(r#"indexOf("monteur") >= 0"#), "la fenêtre du Monteur n'est pas celle de VerdierCAM");
        assert!(s.contains(r#"indexOf(" · VerdierCAM") >= 0"#), "la 3D à côté n'est pas la principale");
        assert!(s.contains("workspace.screenAt(c)"), "l'écran de la souris");
        assert!(s.contains("r.ecrans = workspace.screens"), "la place de chaque écran (idée 14)");
        assert!(s.contains("r.verdiercams.push([w.pid, w.caption"), "chaque VerdierCAM, son processus et son titre");
        assert!(s.contains(r#""unloadScript", "essai""#));
    }

    /// Sur le vrai bureau, à la main : `cargo test -p appli essai_kwin -- --ignored --nocapture`. Ne fait que lire.
    #[test]
    #[ignore]
    fn essai_kwin_sur_le_vrai_bureau() {
        let r = releve();
        eprintln!("{r:?}");
        assert!(r.is_some_and(|r| r.souris.is_some()), "KWin n'a rien dit");
        // Le suivi : deux secondes, quatre relevés au moins.
        let f = std::env::temp_dir().join(format!("monteur-essai-kwin-{}.jsonl", std::process::id()));
        let mut suivi = SuiviPlace::lancer(f.clone(), None);
        std::thread::sleep(Duration::from_millis(2000));
        suivi.arreter();
        let releves = noyau::ecrans::lire_releves(&std::fs::read_to_string(&f).unwrap_or_default());
        let _ = std::fs::remove_file(&f);
        eprintln!("{} relevés en 2 s", releves.len());
        assert!(releves.len() >= 4, "{releves:?}");
    }
}

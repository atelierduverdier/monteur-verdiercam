//! OÙ EST LA FENÊTRE DE VERDIERCAM (07/12/2026, `docs/quinze-idees.md`, idée 2 : « plus jamais la boîte de KDE »). Sous
//! Wayland, un programme ne connaît pas la place des fenêtres des autres : seul KWin la sait. Le Monteur lui confie un
//! petit script (comme `deja_ouvert.rs`), qui cherche la fenêtre de VerdierCAM et rappelle le Monteur par D-Bus avec sa
//! place, son écran et l'échelle de cet écran. L'enregistreur filme alors cette zone, sans la boîte du portail.
//! Sans KWin, ou sans fenêtre de VerdierCAM : `None`, et le Monteur passe par le portail comme avant.

use std::sync::mpsc;
use std::time::Duration;

const CHEMIN: &str = "/fr/atelierduverdier/Monteur/Place";
const INTERFACE: &str = "fr.atelierduverdier.Monteur.Place";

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
/// « VerdierCAM »), sa zone sans la barre de titre, en points du bureau.
fn script_kwin(bus: &str, nom: &str) -> String {
    format!(
        r#"for (const w of workspace.windowList()) {{
    if (!w.normalWindow) continue;
    const classe = (w.resourceClass + " " + w.desktopFileName).toLowerCase();
    if (classe.indexOf("verdiercam") < 0 || classe.indexOf("monteur") >= 0) continue;
    const g = w.clientGeometry;
    const o = w.output;
    callDBus("{bus}", "{CHEMIN}", "{INTERFACE}", "Place",
        [g.x, g.y, g.width, g.height, w.fullScreen ? 1 : 0, o ? o.name : "-", o ? o.devicePixelRatio : 1].join(" "));
    break;
}}
callDBus("org.kde.KWin", "/Scripting", "org.kde.kwin.Scripting", "unloadScript", "{nom}");
"#
    )
}

/// La place de la fenêtre de VerdierCAM, demandée à KWin ; au plus deux secondes d'attente.
pub fn place_de_verdiercam() -> Option<noyau::ecrans::PlaceFenetre> {
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().ok()?;
    let texte = rt.block_on(demander()).inspect_err(|e| eprintln!("place de VerdierCAM : {e}")).ok()?;
    noyau::ecrans::lire_place(&texte)
}

async fn demander() -> Result<String, String> {
    const KWIN: &str = "org.kde.KWin";
    const SCRIPTS: &str = "org.kde.kwin.Scripting";
    let texte = |e: zbus::Error| e.to_string();
    let (envoi, recu) = mpsc::channel();
    let bus = zbus::connection::Builder::session()
        .map_err(texte)?
        .serve_at(CHEMIN, Recepteur { envoi })
        .map_err(texte)?
        .build()
        .await
        .map_err(texte)?;
    let unique = bus.unique_name().map(ToString::to_string).ok_or("pas de nom sur le bus")?;
    let nom = format!("monteur-verdiercam-place-{}", std::process::id());
    let chemin = std::env::temp_dir().join(format!("{nom}.js"));
    std::fs::write(&chemin, script_kwin(&unique, &nom)).map_err(|e| e.to_string())?;
    let chemin_texte = chemin.to_string_lossy().into_owned();
    let resultat = async {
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
        for _ in 0..20 {
            tokio::time::sleep(Duration::from_millis(100)).await;
            if let Ok(t) = recu.try_recv() {
                return Ok(t);
            }
        }
        let _ = bus.call_method(Some(KWIN), "/Scripting", Some(SCRIPTS), "unloadScript", &(nom.as_str(),)).await;
        Err("KWin n'a pas trouvé la fenêtre de VerdierCAM".to_string())
    }
    .await;
    let _ = std::fs::remove_file(&chemin);
    resultat
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_script_vise_verdiercam_et_rappelle_le_monteur() {
        let s = script_kwin(":1.42", "essai");
        assert!(s.contains(r#"callDBus(":1.42", "/fr/atelierduverdier/Monteur/Place", "fr.atelierduverdier.Monteur.Place", "Place""#));
        assert!(s.contains(r#"indexOf("monteur") >= 0"#), "la fenêtre du Monteur n'est pas celle de VerdierCAM");
        assert!(s.contains(r#""unloadScript", "essai""#));
    }
}

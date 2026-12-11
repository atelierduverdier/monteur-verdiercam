//! MESURE AVANT/APRÈS DES ZOOMS PLUS SAGES (11/12/2026). « Avant » : les zooms déjà posés dans le
//! montage d'origine du 11/12/2026 au matin, calculés ce matin-là par le Monteur d'avant ce
//! correctif — lus tels quels, sans y toucher. « Après » : les mêmes journal et vidéo, repris du
//! disque sans être modifiés, mais recalculés avec `analyser_journal` d'aujourd'hui (menus écartés,
//! zooms voisins fusionnés, durée et repos imposés). Affiche pour chaque passage le nombre de
//! zooms, la plus courte durée et le plus court repos entre deux zooms voisins.
//!
//! `cargo run -p noyau --example mesure_zooms`

use noyau::journal::Journal;
use noyau::montage::{Montage, Zoom};
use std::path::{Path, PathBuf};
use std::process::Command;

const MONTAGE: &str = "/home/christophe/VerdierCAM/Vidéos/Montages/2026-12-11 06-05/Monteur/2026-12-11 06-22-53 montage (d'origine, avant les coupes).json";

fn mouvement(video: &Path) -> Vec<f64> {
    let sortie = Command::new("ffmpeg")
        .args(["-v", "error", "-i"])
        .arg(video)
        .args(["-an", "-vf", "fps=10,scale=96:60,format=gray", "-f", "rawvideo", "-"])
        .output()
        .expect("ffmpeg (vérifier qu'il est installé)");
    noyau::analyse::mouvement_image(&sortie.stdout)
}

fn mesures(zooms: &[Zoom]) -> (usize, f64, f64) {
    let mut z: Vec<_> = zooms.iter().filter(|z| z.origine == "journal").collect();
    z.sort_by(|a, b| a.debut.total_cmp(&b.debut));
    let n = z.len();
    let duree_min = z.iter().map(|z| z.fin - z.debut).fold(f64::INFINITY, f64::min);
    let repos_min = z.windows(2).map(|p| p[1].debut - p[0].fin).fold(f64::INFINITY, f64::min);
    (n, duree_min, repos_min)
}

fn main() {
    let valeur: serde_json::Value = serde_json::from_reader(std::fs::File::open(MONTAGE).expect("montage d'origine")).unwrap();
    let mut m = Montage::depuis_valeur(valeur).expect("montage lisible");
    println!("Vidéo : {} s de gestes, {} zooms déjà posés", m.duree, m.zooms.len());

    // AVANT : les zooms tels que le Monteur du 11/12/2026 au matin les avait posés, lus tels quels.
    let (n, d, r) = mesures(&m.zooms);
    println!("AVANT  (montage d'origine)   : {n} zooms, durée mini {d:.1} s, repos mini {r:.1} s");

    // APRÈS : le même journal et la même vidéo, mais recalculés avec les règles d'aujourd'hui.
    let video = PathBuf::from(&m.video);
    let j = Journal::lire(Path::new(&m.journal)).expect("journal lisible");
    let mv = mouvement(&video);
    noyau::analyse::analyser_journal(&j, &mut m, &video, Some(&mv));
    let (n, d, r) = mesures(&m.zooms);
    println!("APRÈS  (zooms plus sages)    : {n} zooms, durée mini {d:.1} s, repos mini {r:.1} s");
}

//! Deux écrans filmés à part, collés en une vidéo qui suit la souris (`noyau::ecrans`, `docs/deux-ecrans.md`) : deux
//! petites vidéos fabriquées par ffmpeg, un écran rouge avec le son et un écran bleu plus petit, et le journal qui dit
//! quand la souris passe de l'un à l'autre.

use std::path::{Path, PathBuf};
use std::process::Command;

use noyau::ecrans::{self, Morceau, Source};
use noyau::journal::Journal;

fn jetable(nom: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("monteur-{nom}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn ffmpeg(args: &[&str]) {
    let s = Command::new("ffmpeg").args(["-v", "error", "-y"]).args(args).status().unwrap();
    assert!(s.success(), "ffmpeg {args:?}");
}

fn sonder(f: &Path, quoi: &str) -> String {
    let s = Command::new("ffprobe")
        .args(["-v", "error", "-of", "default=nw=1:nk=1"])
        .args(quoi.split(' '))
        .arg(f)
        .output()
        .unwrap();
    String::from_utf8_lossy(&s.stdout).trim().to_string()
}

/// La couleur moyenne (r, g, b) de l'image à l'instant `t`.
fn couleur(f: &Path, t: f64) -> (u8, u8, u8) {
    let s = Command::new("ffmpeg")
        .args(["-v", "error", "-ss", &format!("{t}"), "-i"])
        .arg(f)
        .args(["-frames:v", "1", "-vf", "scale=1:1:flags=area", "-f", "rawvideo", "-pix_fmt", "rgb24", "-"])
        .output()
        .unwrap();
    (s.stdout[0], s.stdout[1], s.stdout[2])
}

#[test]
fn la_video_suit_la_souris() {
    let d = jetable("deux-ecrans");
    let rouge = d.join("DP-1.mp4");
    let bleu = d.join("HDMI-A-1.mp4");
    ffmpeg(&["-f", "lavfi", "-i", "color=c=red:s=320x200:r=30:d=8", "-f", "lavfi", "-i", "sine=f=440:d=8", "-shortest", "-c:v", "libx264", "-c:a", "aac", rouge.to_str().unwrap()]);
    ffmpeg(&["-f", "lavfi", "-i", "color=c=blue:s=320x180:r=30:d=8", "-c:v", "libx264", bleu.to_str().unwrap()]);
    // Le journal commence avec la prise : trouver_journal les rapproche par leurs heures.
    let instant = 1_796_000_000.0;
    let journal = d.join("gestes essai.jsonl");
    std::fs::write(
        &journal,
        [
            r#"{"type":"entete","format":1,"debut_ms":1796000000000,"fenetre":{"l":300,"h":150,"l_px":300,"h_px":150},"echelle":1.0,"position":null,"video":false}"#,
            r#"{"t":0,"type":"ecran","fenetre":"principale","nom":"DP-1"}"#,
            r#"{"t":3000,"type":"ecran","fenetre":"a_cote","nom":"HDMI-A-1"}"#,
            r#"{"t":3500,"type":"clic","bouton":"gauche","x":100,"y":50,"dans":"a_cote"}"#,
            r#"{"t":5000,"type":"ecran","fenetre":"principale","nom":"DP-1"}"#,
            r#"{"t":5400,"type":"ecran","fenetre":"a_cote","nom":"HDMI-A-1"}"#,
            r#"{"t":5600,"type":"ecran","fenetre":"principale","nom":"DP-1"}"#,
            r#"{"t":7000,"type":"clic","bouton":"gauche","x":10,"y":10}"#,
        ]
        .join("\n"),
    )
    .unwrap();
    let j = Journal::lire(&journal).unwrap();
    let sources = [
        Source { nom: "DP-1".into(), chemin: rouge, largeur: 320, hauteur: 200, avance: 0.0 },
        Source { nom: "HDMI-A-1".into(), chemin: bleu, largeur: 320, hauteur: 180, avance: 0.0 },
    ];
    let sortie = d.join(format!("{}.mp4", noyau::videos::nom_de_prise(instant)));
    let plan = ecrans::assembler(&sources, Some(&j), 0.0, 8.0, &sortie, ecrans::Guides { instant, ..Default::default() }).unwrap();
    // Les allers-retours rapides de 5 à 5,6 s ne font pas clignoter : la principale reprend à 5 s, une fois.
    assert_eq!(
        plan,
        vec![Morceau { debut: 0.0, fin: 3.0, ecran: 0 }, Morceau { debut: 3.0, fin: 5.0, ecran: 1 }, Morceau { debut: 5.0, fin: 8.0, ecran: 0 }]
    );
    assert_eq!(sonder(&sortie, "-select_streams v:0 -show_entries stream=width,height"), "320\n200");
    assert_eq!(sonder(&sortie, "-select_streams a -show_entries stream=codec_type"), "audio", "le son de la prise est là");
    let duree: f64 = sonder(&sortie, "-show_entries format=duration").parse().unwrap();
    assert!((duree - 8.0).abs() < 0.2, "{duree} s");
    let rouge_a = |t| {
        let (r, _, b) = couleur(&sortie, t);
        r > 150 && b < 100
    };
    let bleu_a = |t| {
        let (r, _, b) = couleur(&sortie, t);
        b > 100 && r < 100
    };
    assert!(rouge_a(1.5) && bleu_a(4.0) && rouge_a(5.3) && rouge_a(7.0));
    // Le journal traduit est à côté, et c'est lui que l'analyse trouvera.
    let traduit = Journal::lire(&ecrans::chemin_journal_traduit(&sortie)).unwrap();
    assert_eq!(traduit.taille_fenetre(), (320, 200));
    let clics: Vec<_> = traduit.evenements.iter().filter(|e| e["type"] == "clic").collect();
    assert_eq!(clics.len(), 2);
    // Le clic de la 3D à côté : l'écran de 320 × 180 est centré dans 320 × 200, 10 px plus bas.
    assert_eq!((clics[0]["x"].as_f64(), clics[0]["y"].as_f64()), (Some(100.0), Some(60.0)));
    let trouve = noyau::journal::trouver_journal(&sortie, 8.0, &[d.clone()]).unwrap();
    assert_eq!(trouve.chemin, ecrans::chemin_journal_traduit(&sortie));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn sans_journal_l_ecran_qui_bouge() {
    let d = jetable("deux-ecrans-image");
    let fixe = d.join("DP-1.mp4");
    let bouge = d.join("DP-2.mp4");
    ffmpeg(&["-f", "lavfi", "-i", "color=c=gray:s=192x120:r=30:d=8", "-c:v", "libx264", fixe.to_str().unwrap()]);
    // Immobile 4 s, puis du bruit qui change à chaque image.
    ffmpeg(&[
        "-f", "lavfi", "-i", "color=c=black:s=192x120:r=30:d=4",
        "-f", "lavfi", "-i", "nullsrc=s=192x120:r=30:d=4,geq=random(1)*255:128:128",
        "-filter_complex", "[0:v][1:v]concat=n=2:v=1[v]", "-map", "[v]", "-c:v", "libx264", bouge.to_str().unwrap(),
    ]);
    let sources = [
        Source { nom: "DP-1".into(), chemin: fixe, largeur: 192, hauteur: 120, avance: 0.0 },
        Source { nom: "DP-2".into(), chemin: bouge, largeur: 192, hauteur: 120, avance: 0.0 },
    ];
    let sortie = d.join("prise.mp4");
    let plan = ecrans::assembler(&sources, None, 0.0, 8.0, &sortie, ecrans::Guides::default()).unwrap();
    assert_eq!(plan.len(), 2, "{plan:?}");
    assert_eq!(plan[1].ecran, 1);
    assert!((3.0..=4.0).contains(&plan[1].debut), "{plan:?}");
    assert!(!ecrans::chemin_journal_traduit(&sortie).exists(), "pas de journal, pas de traduction");
    let _ = std::fs::remove_dir_all(&d);
}

/// La couleur (r, g, b) d'un petit carré de l'image en (x, y), à l'instant `t`.
fn couleur_en(f: &Path, t: f64, x: u32, y: u32) -> (u8, u8, u8) {
    let s = Command::new("ffmpeg")
        .args(["-v", "error", "-ss", &format!("{t}"), "-i"])
        .arg(f)
        .args(["-frames:v", "1", "-vf", &format!("crop=4:4:{x}:{y},scale=1:1:flags=area"), "-f", "rawvideo", "-pix_fmt", "rgb24", "-"])
        .output()
        .unwrap();
    let o = s.stdout;
    assert_eq!(o.len(), 3, "une seule couleur");
    (o[0], o[1], o[2])
}

/// LES DEUX ÉCRANS ENSEMBLE (idée 14) : l'écran rouge montré en entier, le bleu en médaillon dans le coin du bas,
/// du côté où la souris n'est pas (elle est à droite de l'écran rouge : le médaillon va à gauche).
#[test]
fn l_autre_ecran_en_medaillon() {
    let d = jetable("medaillon");
    let rouge = d.join("DP-1.mp4");
    let bleu = d.join("DP-2.mp4");
    ffmpeg(&["-f", "lavfi", "-i", "color=c=red:s=320x200:r=30:d=3", "-f", "lavfi", "-i", "sine=d=3", "-c:v", "libx264", "-c:a", "aac", rouge.to_str().unwrap()]);
    ffmpeg(&["-f", "lavfi", "-i", "color=c=blue:s=320x180:r=30:d=3", "-c:v", "libx264", bleu.to_str().unwrap()]);
    let sources = [
        Source { nom: "DP-1".into(), chemin: rouge, largeur: 320, hauteur: 200, avance: 0.0 },
        Source { nom: "DP-2".into(), chemin: bleu, largeur: 320, hauteur: 180, avance: 0.0 },
    ];
    let releves = vec![ecrans::Releve::lire(r#"{"souris":[250,100],"ecran_souris":"DP-1","ecrans":[["DP-1",0,0,320,200],["DP-2",320,0,320,180]]}"#, 999.0).unwrap()];
    let sortie = d.join("prise.mp4");
    let guides = ecrans::Guides { releves: &releves, instant: 1000.0, medaillon: true };
    let plan = ecrans::assembler(&sources, None, 0.0, 3.0, &sortie, guides).unwrap();
    assert!(plan.iter().all(|m| m.ecran == 0), "{plan:?}");
    // Le médaillon : 80 px de large, 45 de haut, à 4 px des bords : de (4, 151) à (84, 196).
    let (bleu_a, rouge_a) = (|c: (u8, u8, u8)| c.2 > 150 && c.0 < 100, |c: (u8, u8, u8)| c.0 > 150 && c.2 < 100);
    assert!(bleu_a(couleur_en(&sortie, 1.5, 40, 170)), "le médaillon à gauche : {:?}", couleur_en(&sortie, 1.5, 40, 170));
    assert!(rouge_a(couleur_en(&sortie, 1.5, 280, 170)), "rien à droite : {:?}", couleur_en(&sortie, 1.5, 280, 170));
    assert!(rouge_a(couleur_en(&sortie, 1.5, 160, 60)), "l'écran rouge en entier");
    assert!(rouge_a(couleur_en(&sortie, 1.5, 40, 120)), "au-dessus du médaillon, le rouge");
    let duree: f64 = sonder(&sortie, "-show_entries format=duration").parse().unwrap();
    assert!((duree - 3.0).abs() < 0.2, "{duree} s");
    let _ = std::fs::remove_dir_all(&d);
}


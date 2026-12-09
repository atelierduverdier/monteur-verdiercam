//! Les temps morts : un silence ET rien à faire à l'écran. Un silence où l'image bouge d'elle-même
//! (une simulation qui tourne) s'accélère au lieu de se couper (`montage.py` du Monteur 1).

use std::path::Path;

use crate::analyse::mouvement_moyen;
use crate::arrondi::arrondi;
use crate::montage::Coupe;

pub const SILENCE_DB: i32 = -35;
/// Un silence plus court n'est pas un temps mort.
pub const SILENCE_MIN: f64 = 1.2;
/// On laisse ce souffle de part et d'autre d'une coupe.
pub const GARDE: f64 = 0.35;
pub const ACCELERER_MIN: f64 = 3.0;
pub const IMAGE_BOUGE: f64 = 0.9;
pub const ACCELERATION: f64 = 4.0;
/// SANS JOURNAL (07/12/2026, idée 6) : un temps mort au moins aussi long, où l'image ne change jamais plus que ce
/// seuil d'un dixième de seconde au suivant (0–255 par point : le curseur qui bouge un peu y reste dessous), est coupé
/// d'office.
pub const COUPER_D_OFFICE_MIN: f64 = 4.0;
pub const IMAGE_IMMOBILE: f64 = 0.5;

pub fn commande_silences(video: &Path) -> Vec<String> {
    [
        "ffmpeg",
        "-hide_banner",
        "-nostats",
        "-i",
        &video.to_string_lossy(),
        "-vn",
        "-af",
        &format!("silencedetect=noise={SILENCE_DB}dB:d={SILENCE_MIN}"),
        "-f",
        "null",
        "-",
    ]
    .map(String::from)
    .to_vec()
}

/// Le nombre écrit après `cle` dans la ligne (`-?[\d.]+` du Monteur 1).
fn nombre_apres(ligne: &str, cle: &str, signe: bool) -> Option<f64> {
    let reste = &ligne[ligne.find(cle)? + cle.len()..];
    let mut fin = 0;
    for (i, c) in reste.char_indices() {
        if c.is_ascii_digit() || c == '.' || (signe && i == 0 && c == '-') {
            fin = i + c.len_utf8();
        } else {
            break;
        }
    }
    reste[..fin].parse().ok()
}

/// (début, fin) d'après la sortie de `silencedetect` ; un silence qui court jusqu'au bout finit à
/// la durée.
pub fn lire_silences(texte: &str, duree: f64) -> Vec<(f64, f64)> {
    let mut silences = Vec::new();
    let mut debut: Option<f64> = None;
    for ligne in texte.lines() {
        if let Some(d) = nombre_apres(ligne, "silence_start: ", true) {
            debut = Some(d.max(0.0));
        }
        if let Some(f) = nombre_apres(ligne, "silence_end: ", false)
            && let Some(d) = debut.take()
        {
            silences.push((d, f));
        }
    }
    if let Some(d) = debut {
        silences.push((d, duree));
    }
    silences
}

/// Les passages proposés : les silences, moins les moments où l'on agit à l'écran (un réglage
/// qu'on tape en silence se regarde), moins une garde. `actifs` : les instants des gestes (`None`
/// sans journal : tout est seulement proposé, rien n'est coupé ; `decider_sans_journal` coche ensuite le sûr).
pub fn temps_morts(silences: &[(f64, f64)], actifs: Option<&[f64]>, mouvement: Option<&[f64]>) -> Vec<Coupe> {
    let avec_journal = actifs.is_some();
    let mut actifs: Vec<f64> = actifs.unwrap_or_default().to_vec();
    actifs.sort_by(f64::total_cmp);
    let mut coupes = Vec::new();
    for &(a, b) in silences {
        let mut morceaux = vec![(a, b)];
        if !actifs.is_empty() {
            morceaux.clear();
            let mut debut = a;
            for &t in actifs.iter().filter(|&&t| a <= t && t <= b) {
                if t - debut >= SILENCE_MIN {
                    morceaux.push((debut, t - 0.5));
                }
                debut = debut.max(t + 0.8); // on laisse voir la fin d'un geste
            }
            if b - debut >= SILENCE_MIN {
                morceaux.push((debut, b));
            }
        }
        for (x, y) in morceaux {
            let (x, y) = (x + GARDE, y - GARDE);
            if y - x < SILENCE_MIN - 2.0 * GARDE {
                continue;
            }
            let bouge = mouvement
                .filter(|m| !m.is_empty())
                .is_some_and(|m| y - x >= ACCELERER_MIN && mouvement_moyen(m, x, y) > IMAGE_BOUGE);
            coupes.push(Coupe {
                debut: arrondi(x, 3),
                fin: arrondi(y, 3),
                active: avec_journal,
                origine: "temps mort".into(),
                vitesse: if bouge { ACCELERATION } else { 0.0 },
                autres: Default::default(),
            });
        }
    }
    coupes
}
/// DES TEMPS MORTS PLUS MALINS SANS JOURNAL (07/12/2026, `docs/quinze-idees.md`, idée 6 ; le gnome : 296 temps morts
/// à trier à la main). Sans journal, `temps_morts` laisse tout décoché, comme le Monteur 1 : on ne sait pas si l'on
/// agit en silence. Mais l'image le dit en partie. Sont donc cochés d'office :
/// - les passages où l'image bouge seule (déjà accélérés ×4) : la machine ou un calcul qui tourne ;
/// - les silences d'au moins `COUPER_D_OFFICE_MIN` s où l'image ne bouge jamais (rien ne se passe à l'écran).
///
/// Le reste (court, ou un peu de mouvement) reste proposé, décoché. Rend le nombre de coupes cochées.
pub fn decider_sans_journal(coupes: &mut [Coupe], mouvement: &[f64]) -> usize {
    if mouvement.is_empty() {
        return 0;
    }
    let mut cochees = 0;
    for c in coupes.iter_mut().filter(|c| c.origine == "temps mort" && !c.active) {
        let immobile = || {
            let i0 = ((c.debut * crate::analyse::IMAGES_PAR_S) as usize).min(mouvement.len());
            let i1 = ((c.fin * crate::analyse::IMAGES_PAR_S) as usize).clamp(i0, mouvement.len());
            i1 > i0 && mouvement[i0..i1].iter().all(|&m| m <= IMAGE_IMMOBILE)
        };
        if c.vitesse > 1.0 || (c.fin - c.debut >= COUPER_D_OFFICE_MIN && immobile()) {
            c.active = true;
            cochees += 1;
        }
    }
    cochees
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sans_journal_l_immobile_se_coupe_le_mouvement_s_accelere() {
        // 25 s à 10 mesures par seconde : immobile, sauf un bruit (une machine qui tourne) de 8 à 14 s et un mouvement
        // isolé à 18 s.
        let mut mouvement = vec![0.1; 250];
        for m in &mut mouvement[80..140] {
            *m = 3.0;
        }
        mouvement[180] = 2.0;
        let silences = [(0.0, 7.0), (8.0, 14.0), (15.0, 21.0), (21.5, 24.0)];
        let mut coupes = temps_morts(&silences, None, Some(&mouvement));
        assert!(coupes.iter().all(|c| !c.active), "temps_morts reste celui du Monteur 1");
        assert_eq!(decider_sans_journal(&mut coupes, &mouvement), 2);
        let etat: Vec<(f64, bool, bool)> = coupes.iter().map(|c| (c.debut, c.active, c.vitesse > 1.0)).collect();
        assert_eq!(
            etat,
            vec![
                (0.35, true, false),  // 6,3 s immobile : coupé
                (8.35, true, true),   // l'image bouge : accéléré
                (15.35, false, false), // 5,3 s, un mouvement au milieu : proposé seulement
                (21.85, false, false), // 1,8 s, trop court : proposé seulement
            ]
        );
        // Sans mesure de l'image, rien ne change.
        let mut sans = temps_morts(&silences, None, None);
        assert_eq!(decider_sans_journal(&mut sans, &[]), 0);
    }

    #[test]
    fn avec_journal_rien_ne_change() {
        let mouvement = vec![0.0; 200];
        let mut coupes = temps_morts(&[(0.0, 7.0)], Some(&[][..]), Some(&mouvement));
        let avant = coupes.clone();
        assert_eq!(decider_sans_journal(&mut coupes, &mouvement), 0, "déjà cochées avec le journal");
        assert_eq!(coupes, avant);
    }
}

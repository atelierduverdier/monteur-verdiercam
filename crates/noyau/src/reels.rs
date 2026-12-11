//! LES RÉELS PROPOSÉS TOUT SEULS (07/12/2026, `docs/quinze-idees.md`, idée 11 ; le gnome : 17 min dont on tirait les
//! réels à la main). Le Monteur propose 3 à 5 extraits verticaux de 20 à 60 s, chacun avec sa phrase d'accroche lue
//! dans les sous-titres :
//! - un extrait commence au début d'une phrase et finit à la fin d'une phrase ;
//! - il est noté d'après la voix (un chiffre, une mesure, une affirmation courte valent plus), les gestes, les zooms
//!   et la pièce qui apparaît (l'image qui bouge fort après un calme) ;
//! - les extraits ne se chevauchent pas ; les mieux notés viennent d'abord.
//!
//! Le rendu reprend le montage (coupes, zooms, voix) borné à l'extrait, en 1080 × 1920, recadré là où se passe
//! l'action, avec de gros sous-titres en bas, sans vignette ni carton : un réel tient tout seul.

use crate::montage::{Coupe, Montage, rect_source};

pub const DUREE_MIN: f64 = 20.0;
pub const DUREE_MAX: f64 = 60.0;
pub const NOMBRE_MAX: usize = 5;
/// Le texte des sous-titres d'un réel, en fraction de la hauteur : plus gros que les 0,042 d'une vidéo YouTube, il se
/// lit sur un téléphone.
pub const TAILLE_SOUS_TITRES: f64 = 0.055;
/// L'origine des deux coupes qui bornent l'extrait.
pub const ORIGINE: &str = "réel";

#[derive(Debug, Clone, PartialEq)]
pub struct Extrait {
    pub debut: f64,
    pub fin: f64,
    pub note: f64,
    /// La phrase d'accroche : la mieux notée de l'extrait.
    pub accroche: String,
    /// Où est l'action, en fraction de la largeur de l'image peinte (0,5 : au centre).
    pub centre: f64,
}

fn fin_de_phrase(texte: &str) -> bool {
    matches!(texte.trim_end().chars().last(), Some('.' | '!' | '?' | '…'))
}

/// Ce que vaut une phrase dite : un chiffre (une durée, une mesure, un prix) +2, une unité +1, une affirmation courte
/// (3 à 10 mots, qui finit sans question) +1.
pub fn note_phrase(texte: &str) -> f64 {
    const UNITES: [&str; 17] =
        ["mm", "cm", "mètre", "mètres", "minute", "minutes", "seconde", "secondes", "heure", "heures", "degrés", "°", "%", "tours", "passes", "€", "euros"];
    let mots: Vec<&str> = texte.split_whitespace().collect();
    let mut note = 0.0;
    if texte.chars().any(|c| c.is_ascii_digit()) {
        note += 2.0;
    }
    let unite = mots.iter().any(|m| {
        let m = m.trim_matches(|c: char| !c.is_alphanumeric() && !matches!(c, '°' | '%' | '€')).to_lowercase();
        UNITES.contains(&m.as_str())
    });
    if unite {
        note += 1.0;
    }
    if (3..=10).contains(&mots.len()) && fin_de_phrase(texte) && !texte.trim_end().ends_with('?') {
        note += 1.0;
    }
    note
}

/// La durée de `[a, b]` une fois monté : sans les passages coupés, les accélérés raccourcis.
pub fn duree_montee_entre(m: &Montage, a: f64, b: f64) -> f64 {
    let recouvre = |x: f64, y: f64| (y.min(b) - x.max(a)).max(0.0);
    let coupe: f64 = m.coupes_actives().iter().map(|&(x, y)| recouvre(x, y)).sum();
    let gagne: f64 = m.accelerations().iter().map(|&(x, y, v)| recouvre(x, y) * (1.0 - 1.0 / v)).sum();
    (b - a - coupe - gagne).max(0.0)
}

/// La pièce qui apparaît : l'image presque immobile 3 s, puis qui bouge fort 1 s.
fn apparition(mouvement: &[f64], a: f64, b: f64) -> bool {
    let ips = crate::analyse::IMAGES_PAR_S;
    let (avant, apres) = ((3.0 * ips) as usize, ips as usize);
    let (i0, i1) = (((a * ips) as usize).max(avant), ((b * ips) as usize).min(mouvement.len().saturating_sub(apres)));
    (i0..i1).any(|i| {
        let calme = mouvement[i - avant..i].iter().sum::<f64>() / avant as f64;
        let fort = mouvement[i..i + apres].iter().sum::<f64>() / apres as f64;
        calme < crate::temps_morts::IMAGE_IMMOBILE && fort > 3.0 * crate::temps_morts::IMAGE_BOUGE
    })
}

/// Où regarder quand aucun zoom ne couvre l'instant (11/12/2026 : sans ce repli, le cadrage retombait
/// toujours au milieu, une bande fixe pendant tout le réel, souvent ni le panneau de gauche ni l'action) :
/// la moyenne des clics de l'extrait, pondérée par leur nombre ; à défaut, la souris notée pendant la prise
/// (`souris`, `(t, x, y)` en fractions, vide si le journal n'a pas pu être relu) ; le milieu en dernier
/// recours seulement.
fn centre_repli(m: &Montage, a: f64, b: f64, souris: &[(f64, f64, f64)]) -> f64 {
    let clics: Vec<f64> = m.clics.iter().filter(|c| a <= c.t && c.t <= b).map(|c| c.x).collect();
    if !clics.is_empty() {
        return (clics.iter().sum::<f64>() / clics.len() as f64).clamp(0.0, 1.0);
    }
    let souris: Vec<f64> = souris.iter().filter(|&&(t, _, _)| a <= t && t <= b).map(|&(_, x, _)| x).collect();
    if !souris.is_empty() {
        return (souris.iter().sum::<f64>() / souris.len() as f64).clamp(0.0, 1.0);
    }
    0.5
}

/// Où est l'action dans l'image peinte, en fraction de sa largeur : chaque zoom de l'extrait compte pour sa durée, à
/// l'endroit où le rendu peint son centre — qu'il soit montré (`montrer_zooms`) ou appliqué (`z.actif`) ou non : ni
/// l'un ni l'autre ne change où était l'action pendant la prise, seulement si le zoom se voit ou s'applique à
/// l'image ; un zoom éteint d'office dit donc toujours aussi bien où regarder. (Pour la NOTE de l'extrait, en
/// revanche, voir `proposer_avec_souris` : seuls les zooms actifs y comptent.) Le reste du temps suit les clics,
/// puis la souris, le milieu en dernier recours (`centre_repli`).
fn centre_action(m: &Montage, a: f64, b: f64, souris: &[(f64, f64, f64)]) -> f64 {
    let (l, h) = (m.largeur.max(1) as f64, m.hauteur.max(1) as f64);
    let (mut somme, mut poids) = (0.0, 0.0);
    for z in &m.zooms {
        let d = (z.fin.min(b) - z.debut.max(a)).max(0.0);
        if d <= 0.0 {
            continue;
        }
        let place = if m.reglages.montrer_zooms {
            let (x, _, lz, _) = rect_source(z.facteur, z.cx, z.cy, l, h);
            (z.cx * l - x) / lz
        } else {
            z.cx
        };
        somme += place.clamp(0.0, 1.0) * d;
        poids += d;
    }
    let reste = (b - a - poids).max(0.0);
    if poids + reste <= 0.0 { 0.5 } else { (somme + centre_repli(m, a, b, souris) * reste) / (poids + reste) }
}

/// Les extraits proposés, les mieux notés d'abord. `mouvement` : le mouvement de l'image, 10 mesures par seconde
/// (vide : pas d'apparition comptée). Sans sous-titres, rien : on ne sait pas où commencent les phrases.
pub fn proposer(m: &Montage, mouvement: &[f64]) -> Vec<Extrait> {
    proposer_avec_souris(m, mouvement, &[])
}

/// Comme `proposer`, avec en plus la trajectoire de la souris pendant la prise (`(t, x, y)` en
/// fractions, `analyse::lire_gestes(…).souris`) : elle recadre les passages sans zoom et sans clic,
/// à défaut du milieu.
pub fn proposer_avec_souris(m: &Montage, mouvement: &[f64], souris: &[(f64, f64, f64)]) -> Vec<Extrait> {
    let mut st: Vec<&crate::montage::SousTitre> = m.sous_titres.iter().filter(|s| !s.texte.trim().is_empty()).collect();
    st.sort_by(|a, b| a.debut.total_cmp(&b.debut));
    let mut candidats = Vec::new();
    for i in 0..st.len() {
        if i > 0 && !fin_de_phrase(&st[i - 1].texte) {
            continue;
        }
        for j in i..st.len() {
            let (a, b) = (st[i].debut, st[j].fin);
            let duree = duree_montee_entre(m, a, b);
            if duree > DUREE_MAX {
                break;
            }
            if duree < DUREE_MIN || !fin_de_phrase(&st[j].texte) {
                continue;
            }
            let phrases = &st[i..=j];
            let mut note: f64 = phrases.iter().map(|s| note_phrase(&s.texte)).sum();
            note += 0.2 * m.clics.iter().filter(|c| a <= c.t && c.t <= b).count().min(10) as f64;
            // Point 4 (relecture du 11/12/2026) : un zoom éteint d'office (`!z.actif`) ne compte pas pour la note,
            // sinon un passage gagnerait d'un zoom que personne ne verra. Pour le cadrage, lui, `centre_action`
            // garde tous les zooms proposés, actifs ou non (voir son commentaire).
            note += m.zooms.iter().filter(|z| z.actif && z.debut < b && a < z.fin).count().min(3) as f64;
            if apparition(mouvement, a, b) {
                note += 3.0;
            }
            // Par 30 s montées : un long extrait ne gagne pas d'être long.
            let note = note * 30.0 / duree;
            let accroche = phrases
                .iter()
                .fold((f64::MIN, ""), |meilleure, s| {
                    let n = note_phrase(&s.texte);
                    if n > meilleure.0 { (n, s.texte.trim()) } else { meilleure }
                })
                .1
                .to_string();
            candidats.push(Extrait { debut: a, fin: b, note, accroche, centre: centre_action(m, a, b, souris) });
        }
    }
    candidats.sort_by(|x, y| y.note.total_cmp(&x.note).then(x.debut.total_cmp(&y.debut)));
    let mut choisis: Vec<Extrait> = Vec::new();
    for c in candidats {
        if choisis.len() >= NOMBRE_MAX {
            break;
        }
        if !choisis.iter().any(|e| e.debut < c.fin && c.debut < e.fin) {
            choisis.push(c);
        }
    }
    choisis
}

/// Le recadrage vertical d'une image `largeur × hauteur` centré au plus près de `centre`, et la bande qu'il garde
/// (début, largeur, en fractions de la largeur) : les sous-titres s'y écrivent.
pub fn cadre_vertical(centre: f64, largeur: i64, hauteur: i64) -> (String, (f64, f64)) {
    let (l, h) = (largeur.max(1) as f64, hauteur.max(1) as f64);
    let garde = h * 9.0 / 16.0;
    if garde >= l {
        return ("crop=iw:iw*16/9,scale=1080:1920:flags=lanczos".into(), (0.0, 1.0));
    }
    let f = ((centre * l - garde / 2.0) / (l - garde)).clamp(0.0, 1.0);
    (format!("crop=ih*9/16:ih:(iw-ih*9/16)*{f:.4}:0,scale=1080:1920:flags=lanczos"), (f * (l - garde) / l, garde / l))
}

/// Le montage d'un réel : celui de la prise, borné à l'extrait par deux coupes, sans carton ni chapitres, les
/// sous-titres gros et dans la bande gardée.
pub fn montage_du_reel(m: &Montage, e: &Extrait) -> Montage {
    let mut r = m.clone();
    let borne = |debut: f64, fin: f64| Coupe { debut, fin, active: true, origine: ORIGINE.into(), vitesse: 0.0, autres: Default::default() };
    if e.debut > 0.0 {
        r.coupes.push(borne(0.0, e.debut));
    }
    if e.fin < m.duree {
        r.coupes.push(borne(e.fin, m.duree));
    }
    r.insertions.retain(|i| e.debut <= i.t && i.t < e.fin);
    r.chapitres.clear();
    r.reglages.carton_fin = false;
    r.reglages.montrer_sous_titres = true;
    r.reglages.incruster_sous_titres = true;
    r.reglages.taille_sous_titres = TAILLE_SOUS_TITRES;
    r.reglages.bande_sous_titres = Some(cadre_vertical(e.centre, m.largeur, m.hauteur).1);
    r.trier();
    r
}

/// Le fichier d'un réel, à côté de la prise : `<prise> réel 1.mp4`.
pub fn suffixe(rang: usize) -> String {
    format!(" réel {rang}.mp4")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::montage::{Clic, SousTitre, Zoom};

    fn st(debut: f64, fin: f64, texte: &str) -> SousTitre {
        SousTitre { debut, fin, texte: texte.into(), autres: Default::default() }
    }

    /// 4 minutes de paroles fabriquées : des phrases de 5 s, coupées en deux sous-titres une fois sur trois.
    fn prise() -> Montage {
        let mut m = Montage { duree: 240.0, largeur: 1920, hauteur: 1080, ..Default::default() };
        let mut t = 0.0;
        let mut n = 0;
        while t + 5.0 <= 240.0 {
            if n % 3 == 0 {
                m.sous_titres.push(st(t, t + 2.4, "et là on regarde"));
                m.sous_titres.push(st(t + 2.5, t + 4.8, "comment ça se passe."));
            } else {
                m.sous_titres.push(st(t, t + 4.8, "on continue tranquillement le travail."));
            }
            t += 5.0;
            n += 1;
        }
        // Le passage fort : un chiffre, une mesure, des clics et un zoom vers 120 s.
        m.sous_titres.retain(|s| !(120.0 <= s.debut && s.debut < 125.0));
        m.sous_titres.push(st(120.0, 124.8, "Une passe de 3 mm, 20 minutes."));
        for k in 0..6 {
            m.clics.push(Clic { t: 126.0 + k as f64, x: 1500.0, y: 500.0, bouton: "gauche".into(), autres: Default::default() });
        }
        let mut z = Zoom::nouveau(126.0, 134.0);
        z.cx = 0.8;
        m.zooms.push(z);
        m.trier();
        m
    }

    #[test]
    fn les_extraits_tiennent_aux_phrases_sans_se_chevaucher() {
        let m = prise();
        let extraits = proposer(&m, &[]);
        assert!((3..=NOMBRE_MAX).contains(&extraits.len()), "{} extraits", extraits.len());
        for e in &extraits {
            let d = duree_montee_entre(&m, e.debut, e.fin);
            assert!((DUREE_MIN..=DUREE_MAX).contains(&d), "{d} s");
            let premier = m.sous_titres.iter().position(|s| s.debut == e.debut).expect("commence sur un sous-titre");
            assert!(premier == 0 || fin_de_phrase(&m.sous_titres[premier - 1].texte), "commence en pleine phrase");
            let dernier = m.sous_titres.iter().find(|s| s.fin == e.fin).expect("finit sur un sous-titre");
            assert!(fin_de_phrase(&dernier.texte), "finit en pleine phrase");
        }
        for (i, a) in extraits.iter().enumerate() {
            for b in &extraits[i + 1..] {
                assert!(a.fin <= b.debut || b.fin <= a.debut, "chevauchement");
                assert!(a.note >= b.note, "les mieux notés d'abord");
            }
        }
        // Le passage fort gagne, avec sa phrase pour accroche, recadré vers le zoom.
        let premier = &extraits[0];
        assert!(premier.debut <= 120.0 && 134.0 <= premier.fin, "{premier:?}");
        assert_eq!(premier.accroche, "Une passe de 3 mm, 20 minutes.");
        assert!(premier.centre > 0.5, "le zoom est à droite : {}", premier.centre);
    }

    #[test]
    fn les_coupes_comptent_dans_la_duree() {
        let mut m = prise();
        m.coupes.push(Coupe { debut: 10.0, fin: 30.0, active: true, origine: "temps mort".into(), vitesse: 0.0, autres: Default::default() });
        m.coupes.push(Coupe { debut: 40.0, fin: 48.0, active: true, origine: "temps mort".into(), vitesse: 4.0, autres: Default::default() });
        assert_eq!(duree_montee_entre(&m, 0.0, 50.0), 50.0 - 20.0 - 6.0);
        assert!(proposer(&m, &[]).iter().all(|e| duree_montee_entre(&m, e.debut, e.fin) >= DUREE_MIN));
    }

    #[test]
    fn la_piece_qui_apparait_compte() {
        let mut mouvement = vec![0.1; 2400];
        for v in &mut mouvement[2000..2015] {
            *v = 8.0;
        }
        let m = prise();
        let sans = proposer(&m, &[]);
        let avec = proposer(&m, &mouvement);
        let note = |l: &[Extrait]| l.iter().find(|e| e.debut <= 200.0 && 200.0 <= e.fin).map(|e| e.note);
        assert!(note(&avec) > note(&sans), "{:?} {:?}", note(&avec), note(&sans));
    }

    #[test]
    fn sans_sous_titres_rien() {
        assert!(proposer(&Montage { duree: 120.0, ..Default::default() }, &[]).is_empty());
    }

    /// Point 4 (relecture du 11/12/2026) : un zoom éteint d'office ne doit pas gonfler la note d'un passage, sinon
    /// un zoom que personne ne voit ferait gagner un extrait sur un autre. Sabotage : retirer `z.actif &&` du filtre
    /// de la note (dans `proposer_avec_souris`) fait échouer cette assertion (les deux notes redeviendraient égales).
    #[test]
    fn un_zoom_eteint_ne_compte_pas_pour_la_note() {
        let avec_actif = prise();
        let mut sans_actif = prise();
        sans_actif.zooms[0].actif = false;
        let note = |m: &Montage| proposer(m, &[]).into_iter().find(|e| e.debut <= 126.0 && 126.0 <= e.fin).map(|e| e.note);
        assert!(note(&avec_actif) > note(&sans_actif), "{:?} {:?}", note(&avec_actif), note(&sans_actif));
    }

    // -----------------------------------------------------------------------
    //  LE RECADRAGE SUIT L'ACTION, PAS SEULEMENT LES ZOOMS (11/12/2026 : sans clic ni zoom, le
    //  cadrage retombait au milieu, une bande fixe pendant tout le réel)
    // -----------------------------------------------------------------------

    fn montage_simple(duree: f64) -> Montage {
        Montage { duree, largeur: 1920, hauteur: 1080, ..Default::default() }
    }

    /// Un zoom caché (`montrer_zooms` décoché) compte toujours pour le cadrage : seul son dessin
    /// disparaît, pas sa position. Sabotage : faire retomber `centre_action` à `z.cx` seulement
    /// quand `montrer_zooms` est vrai (jamais sinon) ferait échouer cette assertion.
    #[test]
    fn un_zoom_cache_compte_toujours_pour_le_cadrage() {
        let mut m = montage_simple(30.0);
        m.reglages.montrer_zooms = false;
        let mut z = Zoom::nouveau(2.0, 8.0);
        z.cx = 0.9;
        m.zooms.push(z);
        let centre = centre_action(&m, 0.0, 10.0, &[]);
        assert!(centre > 0.5, "le zoom compte même caché : {centre}");
    }

    /// SANS ZOOM, LE CADRE SUIT LES CLICS DE L'EXTRAIT, PAS LE MILIEU. Sabotage : remettre `0.5 *
    /// reste` dans `centre_action` (au lieu de `centre_repli(…) * reste`) fait échouer cette
    /// assertion (le centre resterait collé à 0,5 malgré des clics à droite).
    #[test]
    fn extrait_sans_zoom_avec_des_clics_a_droite_cadre_a_droite() {
        let mut m = montage_simple(30.0);
        for k in 0..4 {
            m.clics.push(Clic { t: 2.0 + k as f64, x: 0.9, y: 0.5, bouton: "gauche".into(), autres: Default::default() });
        }
        let centre = centre_action(&m, 0.0, 10.0, &[]);
        assert!(centre > 0.5, "les clics sont à droite : {centre}");
    }

    /// NI ZOOM NI CLIC : LA SOURIS NOTÉE PENDANT LA PRISE PREND LE RELAIS.
    #[test]
    fn sans_zoom_ni_clic_le_cadre_suit_la_souris() {
        let m = montage_simple(30.0);
        let souris: Vec<(f64, f64, f64)> = (0..5).map(|k| (2.0 + k as f64, 0.85, 0.5)).collect();
        let centre = centre_action(&m, 0.0, 10.0, &souris);
        assert!(centre > 0.5, "la souris est à droite : {centre}");
    }

    /// RIEN DU TOUT : LE MILIEU, EN DERNIER RECOURS SEULEMENT.
    #[test]
    fn sans_rien_le_cadre_reste_au_milieu() {
        assert_eq!(centre_action(&montage_simple(30.0), 0.0, 10.0, &[]), 0.5);
    }

    /// Un clic de l'extrait l'emporte sur la souris, même si elle est plus nombreuse : les clics
    /// disent mieux où est l'action qu'un simple passage de la souris.
    #[test]
    fn un_clic_l_emporte_sur_la_souris() {
        let mut m = montage_simple(30.0);
        m.clics.push(Clic { t: 5.0, x: 0.9, y: 0.5, bouton: "gauche".into(), autres: Default::default() });
        let souris: Vec<(f64, f64, f64)> = (0..5).map(|k| (2.0 + k as f64, 0.1, 0.5)).collect();
        let centre = centre_action(&m, 0.0, 10.0, &souris);
        assert!(centre > 0.5, "le clic (à droite) l'emporte sur la souris (à gauche) : {centre}");
    }

    #[test]
    fn le_montage_du_reel_est_borne_et_sans_carton() {
        let m = prise();
        let e = Extrait { debut: 100.0, fin: 140.0, note: 1.0, accroche: String::new(), centre: 0.8 };
        let r = montage_du_reel(&m, &e);
        assert!((r.duree_montee() - 40.0).abs() < 1e-9, "{}", r.duree_montee());
        assert!(!r.reglages.carton_fin);
        assert_eq!(r.reglages.taille_sous_titres, TAILLE_SOUS_TITRES);
        let (x, l) = r.reglages.bande_sous_titres.expect("bande");
        assert!((l - 1080.0 * 9.0 / 16.0 / 1920.0).abs() < 1e-9);
        assert!(x > 0.5, "la bande suit l'action à droite : {x}");
        // La prise elle-même ne bouge pas.
        assert_eq!(m.coupes.len(), prise().coupes.len());
    }

    #[test]
    fn le_cadre_vertical_reste_dans_l_image() {
        assert_eq!(cadre_vertical(0.5, 1920, 1080).0, "crop=ih*9/16:ih:(iw-ih*9/16)*0.5000:0,scale=1080:1920:flags=lanczos");
        assert!(cadre_vertical(0.0, 1920, 1080).0.contains("*0.0000:0"));
        assert!(cadre_vertical(1.0, 1920, 1080).0.contains("*1.0000:0"));
        assert_eq!(cadre_vertical(0.5, 600, 1080).1, (0.0, 1.0), "déjà plus haute que 9:16");
    }

    #[test]
    fn la_note_d_une_phrase() {
        assert_eq!(note_phrase("Une passe de 3 mm."), 4.0);
        assert_eq!(note_phrase("et là on regarde"), 0.0);
        assert_eq!(note_phrase("C'est fini ?"), 0.0);
        assert_eq!(note_phrase("La pièce est finie."), 1.0);
    }
}

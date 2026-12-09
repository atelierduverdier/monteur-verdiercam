//! LIRE PLUS VITE SANS VOIX DE SOURIS (08/12/2026, `docs/quinze-idees.md`, idée 9 : « Relire en 5 minutes »). À ×2,
//! jouer les échantillons deux fois plus vite monterait la voix d'une octave. On garde donc la hauteur : le son est
//! découpé en fenêtres de 30 ms, prises dans la prise `vitesse` fois plus loin à chaque pas, et recollées en fondu
//! (WSOLA). Chaque fenêtre est cherchée, à 8 ms près, là où elle ressemble le plus à la suite naturelle de la
//! précédente : les ondes se recollent en phase, sans grésillement.
//!
//! Le son entre et sort entrelacé gauche-droite, à la fréquence de la sortie.

/// Longueur d'une fenêtre (s).
const FENETRE_S: f64 = 0.030;
/// Jusqu'où une fenêtre est cherchée autour de sa place (s).
const RECHERCHE_S: f64 = 0.008;

pub struct Etirement {
    vitesse: f64,
    /// Fenêtre (n images), pas de sortie (n / 2), recherche (en images).
    n: usize,
    pas: usize,
    recherche: usize,
    /// Fenêtre de Hann : deux moitiés qui se chevauchent font 1.
    hann: Vec<f32>,
    /// Le son reçu et pas encore tout lu, entrelacé.
    entree: Vec<f32>,
    /// Où prendre la prochaine fenêtre dans `entree` (en images), avant la recherche.
    origine: f64,
    /// La suite naturelle de la dernière fenêtre prise, dans `entree`.
    naturel: Option<usize>,
    /// La seconde moitié de la dernière fenêtre, en attente de la suivante.
    queue: Vec<f32>,
}

impl Etirement {
    pub fn new(frequence: u32, vitesse: f64) -> Self {
        let n = ((frequence as f64 * FENETRE_S) as usize / 2 * 2).max(16);
        let pas = n / 2;
        let hann = (0..n).map(|i| (0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / n as f64).cos()) as f32).collect();
        Self {
            vitesse: vitesse.max(0.25),
            n,
            pas,
            recherche: (frequence as f64 * RECHERCHE_S) as usize,
            hann,
            entree: Vec::new(),
            origine: 0.0,
            naturel: None,
            queue: vec![0.0; pas * 2],
        }
    }

    pub fn vitesse(&self) -> f64 {
        self.vitesse
    }

    /// Le début de la fenêtre qui ressemble le plus à la suite naturelle de la précédente, autour de `p`.
    fn chercher(&self, p: usize, naturel: usize) -> usize {
        let mono = |i: usize| self.entree[2 * i] + self.entree[2 * i + 1];
        let premier = p.saturating_sub(self.recherche);
        let mut meilleur = (f32::MIN, p);
        // Un essai sur deux, un point sur quatre : assez pour la phase d'une voix, sans tout calculer.
        for debut in (premier..=p + self.recherche).step_by(2) {
            let (mut produit, mut energie) = (0.0f32, 1e-9f32);
            for i in (0..self.pas).step_by(4) {
                let a = mono(debut + i);
                produit += a * mono(naturel + i);
                energie += a * a;
            }
            let note = produit / energie.sqrt();
            if note > meilleur.0 {
                meilleur = (note, debut);
            }
        }
        meilleur.1
    }

    /// Le son étiré de ce morceau : ce qui est prêt à sortir (à ×1, le morceau tel quel).
    pub fn pousser(&mut self, morceau: &[f32]) -> Vec<f32> {
        if (self.vitesse - 1.0).abs() < 1e-6 {
            return morceau.to_vec();
        }
        self.entree.extend_from_slice(morceau);
        let mut sortie = Vec::new();
        loop {
            let images = self.entree.len() / 2;
            let p = self.origine.round() as usize;
            let mut besoin = p + self.recherche + self.n;
            if let Some(nat) = self.naturel {
                besoin = besoin.max(nat + self.n);
            }
            if images < besoin {
                break;
            }
            let debut = self.naturel.map_or(p, |nat| self.chercher(p, nat));
            for i in 0..self.pas {
                for c in 0..2 {
                    sortie.push(self.queue[2 * i + c] + self.hann[i] * self.entree[2 * (debut + i) + c]);
                    self.queue[2 * i + c] = self.hann[self.pas + i] * self.entree[2 * (debut + self.pas + i) + c];
                }
            }
            self.naturel = Some(debut + self.pas);
            self.origine += self.pas as f64 * self.vitesse;
            // Ce qui ne servira plus s'en va.
            let garder = (self.origine as usize).saturating_sub(self.recherche).min(debut + self.pas);
            if garder > 0 {
                self.entree.drain(..2 * garder);
                self.origine -= garder as f64;
                self.naturel = self.naturel.map(|n| n - garder);
            }
        }
        sortie
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sinus(frequence: u32, hz: f64, secondes: f64) -> Vec<f32> {
        let n = (frequence as f64 * secondes) as usize;
        (0..n).flat_map(|i| {
            let v = (0.5 * (std::f64::consts::TAU * hz * i as f64 / frequence as f64).sin()) as f32;
            [v, v]
        })
        .collect()
    }

    /// Les passages par zéro de la voie gauche, par seconde : deux par période.
    fn passages_par_s(s: &[f32], frequence: u32) -> f64 {
        let g: Vec<f32> = s.iter().step_by(2).copied().collect();
        let n = g.windows(2).filter(|w| (w[0] < 0.0) != (w[1] < 0.0)).count();
        n as f64 / (g.len() as f64 / frequence as f64)
    }

    fn efficace(s: &[f32]) -> f64 {
        (s.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / s.len() as f64).sqrt()
    }

    /// À ×2, 2 s de son en donnent 1, à la même hauteur (440 Hz) et au même volume, sans trou ni bosse au recollage.
    #[test]
    fn deux_fois_plus_court_a_la_meme_hauteur() {
        let f = 48_000;
        let son = sinus(f, 440.0, 2.0);
        let mut e = Etirement::new(f, 2.0);
        let mut sortie = Vec::new();
        for morceau in son.chunks(2 * 1024) {
            sortie.extend(e.pousser(morceau));
        }
        let images = sortie.len() / 2;
        assert!((images as f64 - 48_000.0).abs() < 3_000.0, "{images} images pour 1 s attendue");
        let milieu = &sortie[2 * 4_800..2 * (images - 4_800)];
        let hz = passages_par_s(milieu, f) / 2.0;
        assert!((hz - 440.0).abs() < 10.0, "{hz} Hz au lieu de 440");
        let v = efficace(milieu);
        assert!((v - 0.5 / 2f64.sqrt()).abs() < 0.03, "volume efficace {v}");
        // Pas de saut d'un échantillon au suivant plus grand qu'une sinusoïde n'en fait (0,5 × 2π × 440 / 48 000 ≈ 0,029).
        let saut = milieu.iter().step_by(2).collect::<Vec<_>>().windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0f32, f32::max);
        assert!(saut < 0.06, "un saut de {saut} au recollage");
    }

    /// À ×1, rien ne change.
    #[test]
    fn a_vitesse_normale_tel_quel() {
        let son = sinus(44_100, 300.0, 0.1);
        assert_eq!(Etirement::new(44_100, 1.0).pousser(&son), son);
    }
}

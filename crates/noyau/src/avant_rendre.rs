//! LA LISTE « AVANT DE RENDRE » (07/12/2026, `docs/quinze-idees.md`, idée 4 ; Christophe : « on va prendre tout ce
//! qu'il propose »). Le gnome est sorti sans carton de fin : la vignette n'était pas écrite, et on ne l'a su qu'après le
//! rendu. La boîte Rendre dit donc, avant de lancer, ce qui manque à une vidéo pour YouTube. Elle prévient sans bloquer.

/// Ce qui peut manquer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Manque {
    /// Pas de vignette écrite : ni 3 s en tête, ni version « avec vignette ».
    Vignette,
    /// Le titre de la vignette (et de YouTube) est vide.
    Titre,
    /// Le carton « Réalisé avec VerdierCAM » est décoché.
    Carton,
    /// Des sous-titres que personne n'a relus (le panneau Texte jamais ouvert pour cette prise).
    TexteNonRelu,
}

impl Manque {
    /// La ligne affichée, en rouge, dans la boîte Rendre.
    pub fn texte(self) -> &'static str {
        match self {
            Manque::Vignette => "Vignette pas écrite : ni 3 s en tête, ni version avec vignette",
            Manque::Titre => "Titre vide",
            Manque::Carton => "Pas de carton « Réalisé avec VerdierCAM » à la fin",
            Manque::TexteNonRelu => "Sous-titres pas relus",
        }
    }
}

/// Ce que la boîte Rendre sait de la prise.
#[derive(Debug, Clone, Default)]
pub struct EtatPrise {
    pub vignette_ecrite: bool,
    pub titre: String,
    pub carton: bool,
    pub sous_titres: usize,
    pub texte_relu: bool,
}

/// Les manques, dans l'ordre où on les règle. `youtube` : le préréglage est fait pour YouTube (vignette, carton,
/// sous-titres) ; un brouillon, un court ou un GIF n'en demande aucun.
pub fn manques(e: &EtatPrise, youtube: bool) -> Vec<Manque> {
    if !youtube {
        return Vec::new();
    }
    let mut m = Vec::new();
    if !e.vignette_ecrite {
        m.push(Manque::Vignette);
    }
    if e.titre.trim().is_empty() {
        m.push(Manque::Titre);
    }
    if !e.carton {
        m.push(Manque::Carton);
    }
    if e.sous_titres > 0 && !e.texte_relu {
        m.push(Manque::TexteNonRelu);
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tout_la() -> EtatPrise {
        EtatPrise { vignette_ecrite: true, titre: "Le gnome".into(), carton: true, sous_titres: 120, texte_relu: true }
    }

    #[test]
    fn rien_quand_tout_est_la() {
        assert!(manques(&tout_la(), true).is_empty());
    }

    #[test]
    fn chaque_manque_se_dit_une_fois() {
        let e = EtatPrise { vignette_ecrite: false, titre: "  ".into(), carton: false, sous_titres: 3, texte_relu: false };
        assert_eq!(manques(&e, true), vec![Manque::Vignette, Manque::Titre, Manque::Carton, Manque::TexteNonRelu]);
        for (champ, attendu) in [
            (EtatPrise { vignette_ecrite: false, ..tout_la() }, Manque::Vignette),
            (EtatPrise { titre: String::new(), ..tout_la() }, Manque::Titre),
            (EtatPrise { carton: false, ..tout_la() }, Manque::Carton),
            (EtatPrise { texte_relu: false, ..tout_la() }, Manque::TexteNonRelu),
        ] {
            assert_eq!(manques(&champ, true), vec![attendu]);
        }
    }

    #[test]
    fn sans_sous_titres_rien_a_relire_et_hors_youtube_rien() {
        assert!(manques(&EtatPrise { sous_titres: 0, texte_relu: false, ..tout_la() }, true).is_empty());
        assert!(manques(&EtatPrise::default(), false).is_empty());
    }
}

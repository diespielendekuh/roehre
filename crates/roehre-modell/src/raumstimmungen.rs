//! Fertige Stimmungen für den 3D-Raum: eine Auswahl statt elf Regler. Eine Stimmung setzt nur,
//! was Licht und Wetter ausmacht; Kamera, Konsole, Spielbild und Aufwand bleiben, wie der
//! Spieler sie gewählt hat. Jede setzt dieselben Optionen, damit nach dem Umschalten nichts von
//! der vorigen Stimmung übrig bleibt.

use crate::{Einstellungen, Texte, Wert};

#[derive(Clone, Copy, Debug, PartialEq)]
enum W {
    Z(f64),
    A(&'static str),
    S(bool),
}

/// Eine benannte Stimmung des 3D-Raums (Szene `herbst`).
#[derive(Clone, Copy, Debug)]
pub struct Raumstimmung {
    pub schluessel: &'static str,
    pub name: Texte,
    pub beschreibung: Texte,
    werte: [(&'static str, W); 11],
}

impl Raumstimmung {
    /// Die Optionen dieser Stimmung mit ihren Werten.
    pub fn werte(&self) -> impl Iterator<Item = (&'static str, Wert)> + '_ {
        self.werte.iter().map(|(k, w)| {
            let w = match *w {
                W::Z(z) => Wert::Zahl(z),
                W::A(a) => Wert::Auswahl(a.into()),
                W::S(s) => Wert::Schalter(s),
            };
            (*k, w)
        })
    }

    pub fn anwenden(&self, e: &mut Einstellungen) {
        for (k, w) in self.werte() {
            e.setze(k, w);
        }
    }

    /// Stehen alle Optionen genau so? (Fürs Menü: sonst „eigene Einstellung“ anzeigen.)
    pub fn passt(&self, e: &Einstellungen) -> bool {
        self.werte().all(|(k, w)| match w {
            Wert::Zahl(z) => (e.zahl(k) - z).abs() < 1e-6,
            w => *e.wert(k) == w,
        })
    }
}

#[allow(clippy::too_many_arguments)]
const fn werte(
    tageszeit: &'static str,
    wetter: &'static str,
    wind: f64,
    dunst: f64,
    licht: f64,
    lampenfarbe: f64,
    flackern: f64,
    kerze: bool,
    helligkeit: f64,
    bildlicht: f64,
) -> [(&'static str, W); 11] {
    [
        ("raum.szene", W::A("herbst")),
        ("raum.tageszeit", W::A(tageszeit)),
        ("raum.wetter", W::A(wetter)),
        ("raum.wind", W::Z(wind)),
        ("raum.dunst", W::Z(dunst)),
        ("raum.licht", W::Z(licht)),
        ("raum.lampenfarbe", W::Z(lampenfarbe)),
        ("raum.flackern", W::Z(flackern)),
        ("raum.kerze", W::S(kerze)),
        ("raum.helligkeit", W::Z(helligkeit)),
        ("raum.bildlicht", W::Z(bildlicht)),
    ]
}

static STIMMUNGEN: &[Raumstimmung] = &[
    Raumstimmung {
        schluessel: "herbsttag",
        name: Texte::de_en("Ein Herbsttag", "An autumn day"),
        beschreibung: Texte::de_en(
            "Der Nachmittag geht langsam in den Abend über, draußen wird es dunkel und irgendwann regnet es.",
            "The afternoon slowly turns into evening, it gets dark outside and at some point it rains.",
        ),
        werte: werte("wechsel", "wechselhaft", 0.5, 0.5, 1.0, 2500.0, 0.4, true, 1.0, 1.0),
    },
    Raumstimmung {
        schluessel: "abendsonne",
        name: Texte::de_en("Abendsonne", "Evening sun"),
        beschreibung: Texte::de_en(
            "Die Sonne steht tief zwischen den Bäumen und zieht Lichtstrahlen durchs Zimmer.",
            "The sun hangs low between the trees and draws shafts of light through the room.",
        ),
        werte: werte("abendrot", "klar", 0.4, 0.65, 0.7, 2500.0, 0.2, false, 1.0, 1.0),
    },
    Raumstimmung {
        schluessel: "regenabend",
        name: Texte::de_en("Regenabend", "Rainy evening"),
        beschreibung: Texte::de_en(
            "Regen läuft an der Scheibe herunter, der Wind geht durch die Bäume, die Kerze brennt.",
            "Rain runs down the window, wind moves through the trees, the candle burns.",
        ),
        werte: werte("daemmerung", "regen", 0.75, 0.4, 0.9, 2400.0, 0.5, true, 1.0, 1.1),
    },
    Raumstimmung {
        schluessel: "nebelmorgen",
        name: Texte::de_en("Nebelmorgen", "Foggy morning"),
        beschreibung: Texte::de_en(
            "Kühles, stilles Licht. Von den Bäumen sieht man nur die vorderen.",
            "Cool, quiet light. Only the nearest trees can be made out.",
        ),
        werte: werte("morgen", "nebel", 0.2, 0.6, 0.55, 2700.0, 0.2, false, 1.0, 1.0),
    },
    Raumstimmung {
        schluessel: "kerzenschein",
        name: Texte::de_en("Kerzenschein", "Candlelight"),
        beschreibung: Texte::de_en(
            "Nacht, die Stehlampe ist weit heruntergedreht, auf der Fensterbank flackert die Kerze.",
            "Night, the floor lamp is turned far down, the candle flickers on the window sill.",
        ),
        werte: werte("nacht", "klar", 0.3, 0.45, 0.3, 2000.0, 0.4, true, 1.1, 1.2),
    },
    Raumstimmung {
        schluessel: "nur_der_fernseher",
        name: Texte::de_en("Nur der Fernseher", "Only the TV"),
        beschreibung: Texte::de_en(
            "Alle Lichter aus. Nur das Spiel und ein wenig Mondlicht erhellen das Zimmer.",
            "All lights off. Only the game and a little moonlight light the room.",
        ),
        werte: werte("nacht", "klar", 0.4, 0.4, 0.0, 2500.0, 0.0, false, 1.4, 1.6),
    },
];

/// Alle Stimmungen in Menüreihenfolge; die erste entspricht den Standardwerten.
pub fn raumstimmungen() -> &'static [Raumstimmung] {
    STIMMUNGEN
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stimmungen_sind_gueltig_und_die_erste_ist_der_standard() {
        assert!(raumstimmungen()[0].passt(&Einstellungen::standard()));
        for s in raumstimmungen() {
            assert!(s.name.en.is_some() && s.beschreibung.en.is_some(), "{}", s.schluessel);
            let mut e = Einstellungen::standard();
            for (k, w) in s.werte() {
                assert_eq!(e.setze(k, w), vec![], "{} {k}", s.schluessel);
            }
            assert!(s.passt(&e), "{}", s.schluessel);
            assert_eq!(raumstimmungen().iter().filter(|a| a.passt(&e)).count(), 1, "{}", s.schluessel);
        }
    }
}

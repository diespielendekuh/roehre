//! Tageszeit und Wetter der Szene `herbst`: aus Uhrzeit, Wolken, Nebel und Regen entstehen die
//! Farben von Himmel, Sonne, Mond und Dunst und das Licht, das durchs Fenster fällt.
//!
//! Alles rechnet die CPU einmal je Bild; der Shader bekommt fertige Farben. Die Werte sind
//! Strahldichten in linearem Licht, wie der Raum sie abbildet: 0,057 wird auf dem Bildschirm
//! mittleres Grau, 0,36 fast Weiß (Belichtung 2,6, filmischer Tonwert).

use roehre_wgpu::Einstellungen;

/// Welche Szene gezeigt wird (Option `raum.szene`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Szenenart {
    /// Zimmer im Spätherbst: großes Fenster, Park mit Bäumen im Wind, Tageszeit und Wetter
    #[default]
    Herbst,
    /// Das Wohnzimmer bei Nacht im Stil der späten PS2-Zeit (Stand November 2026)
    Klassisch,
}

impl Szenenart {
    pub fn aus(wert: &str) -> Self {
        if wert == "klassisch" { Szenenart::Klassisch } else { Szenenart::Herbst }
    }
}

/// Aufwand der Szene `herbst` (Option `raum.qualitaet`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Qualitaet {
    /// ohne Lichtstrahlen, einfache Schatten, der Blick nach draußen in halber Auflösung
    Sparsam,
    #[default]
    Mittel,
    /// weichere Schatten, feinere Lichtstrahlen, der Blick nach draußen in voller Auflösung
    Hoch,
}

impl Qualitaet {
    pub fn aus(wert: &str) -> Self {
        match wert {
            "sparsam" => Qualitaet::Sparsam,
            "hoch" => Qualitaet::Hoch,
            _ => Qualitaet::Mittel,
        }
    }
}

/// Was sich an der Szene `herbst` über Kamera und Lampe hinaus einstellen lässt.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stimmung {
    /// Uhrzeit draußen in Stunden (0 … 24)
    pub uhr: f32,
    /// Bewölkung 0 … 1
    pub wolken: f32,
    /// Nebel draußen 0 … 1
    pub nebel: f32,
    /// Regen 0 … 1
    pub regen: f32,
    /// Nässe auf Scheibe und Weg 0 … 1 (hält nach dem Regen noch einige Minuten an)
    pub naesse: f32,
    /// Wind 0 … 1: Bäume, Laub, Vorhang
    pub wind: f32,
    /// Licht, das der Fernseher ins Zimmer wirft (1 = natürlich, 0 = keins)
    pub bildlicht: f32,
    /// Spiegelungen im Glas des Fernsehers 0 … 1
    pub spiegelung: f32,
    /// Grundhelligkeit des Zimmers (1 = wie gedacht)
    pub helligkeit: f32,
    /// Dunst, Lichtstrahlen und Staub in der Luft 0 … 1
    pub dunst: f32,
    /// Kerze auf der Fensterbank
    pub kerze: bool,
    /// Farbtemperatur der Stehlampe in Kelvin
    pub lampenfarbe: f32,
    pub qualitaet: Qualitaet,
}

impl Default for Stimmung {
    fn default() -> Self {
        Self {
            uhr: 17.9,
            wolken: 0.45,
            nebel: 0.25,
            regen: 0.0,
            naesse: 0.0,
            wind: 0.5,
            bildlicht: 1.0,
            spiegelung: 0.5,
            helligkeit: 1.0,
            dunst: 0.5,
            kerze: true,
            lampenfarbe: 2500.0,
            qualitaet: Qualitaet::Mittel,
        }
    }
}

/// Uhrzeiten der festen Tageszeiten (Option `raum.tageszeit`).
fn feste_uhr(wert: &str) -> Option<f32> {
    Some(match wert {
        "nachmittag" => 15.6,
        "abendrot" => 16.95,
        "daemmerung" => 18.15,
        "nacht" => 22.0,
        "morgen" => 7.1,
        _ => return None,
    })
}

/// Uhrzeit beim Tageszeitenwechsel: Beginn am späten Nachmittag, nach `dauer` Minuten ist es
/// dunkel; Nacht und Vormittag laufen schneller durch, denn dort ändert sich wenig. Ein ganzer
/// Tag dauert so das 3,4-Fache der eingestellten Zeit.
fn uhr_im_wechsel(zeit: f32, dauer: f32) -> f32 {
    const ABSCHNITTE: [(f32, f32, f32); 4] = [(15.7, 19.2, 1.0), (19.2, 29.6, 1.1), (29.6, 33.0, 0.8), (33.0, 39.7, 0.5)];
    let summe: f32 = ABSCHNITTE.iter().map(|a| a.2).sum();
    let mut t = (zeit.max(0.0) / 60.0 / dauer.max(0.1)).rem_euclid(summe);
    for (von, bis, anteil) in ABSCHNITTE {
        if t < anteil {
            return (von + (bis - von) * t / anteil) % 24.0;
        }
        t -= anteil;
    }
    15.7
}

fn glatt(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Wechselhaftes Wetter: (Wolken, Nebel, Regen) zur Zeit `zeit` (Sekunden). Ein Durchlauf dauert
/// 34 Minuten: aufgelockert, zuziehen, Regen, danach Dunst, der sich wieder auflöst. Kein
/// Durchlauf regnet gleich stark. Der erste Sonnenuntergang (mit der Standard-Tagesdauer nach
/// neun bis zwölf Minuten) bleibt frei; der Regen kommt mit der Dunkelheit.
fn wechselhaft(zeit: f32) -> [f32; 3] {
    let t = zeit.max(0.0) / 60.0;
    let runde = (t / 34.0).floor();
    let m = t - runde * 34.0;
    let staerke = 0.55 + 0.4 * (runde * 2.399 + 0.9).sin().abs();
    let regen = glatt(14.5, 18.0, m) * (1.0 - glatt(22.5, 25.5, m)) * staerke;
    let wolken = 0.34 + 0.60 * glatt(11.5, 15.5, m) * (1.0 - glatt(25.0, 31.0, m)) + 0.08 * (t * 0.9).sin();
    let nebel = 0.16 + 0.55 * glatt(21.5, 26.5, m) * (1.0 - glatt(28.5, 33.5, m)) + 0.15 * glatt(14.0, 17.0, m) * (1.0 - glatt(21.5, 24.5, m));
    [wolken.clamp(0.0, 1.0), nebel, regen]
}

fn wetter(wert: &str, zeit: f32) -> [f32; 3] {
    // sachtes Auf und Ab, damit auch festes Wetter lebt
    let auf_ab = 0.5 + 0.5 * (zeit / 97.0).sin() * (zeit / 61.0 + 1.0).cos();
    match wert {
        "klar" => [0.22 + 0.12 * auf_ab, 0.10, 0.0],
        "nebel" => [0.70, 0.80 + 0.20 * auf_ab, 0.0],
        "regen" => [0.95, 0.35, 0.45 + 0.45 * auf_ab],
        _ => wechselhaft(zeit),
    }
}

impl Stimmung {
    /// Liest die Optionen der Gruppe `raum`; `zeit` in Sekunden seit dem Start.
    pub fn aus_einstellungen(e: &Einstellungen, zeit: f32) -> Self {
        let uhr = feste_uhr(e.auswahl("raum.tageszeit")).unwrap_or_else(|| uhr_im_wechsel(zeit, e.zahl("raum.tagesdauer") as f32));
        let art = e.auswahl("raum.wetter");
        let [wolken, nebel, regen] = wetter(art, zeit);
        // Nässe: der stärkste Regen der letzten vier Minuten, langsam abklingend
        let naesse = (0..12).map(|k| wetter(art, (zeit - k as f32 * 20.0).max(0.0))[2] * (1.0 - k as f32 / 12.0)).fold(0.0f32, f32::max);
        Self {
            uhr,
            wolken,
            nebel,
            regen,
            naesse: (naesse * 1.4).min(1.0),
            wind: e.zahl("raum.wind") as f32,
            bildlicht: e.zahl("raum.bildlicht") as f32,
            spiegelung: e.zahl("raum.glasspiegelung") as f32,
            helligkeit: e.zahl("raum.helligkeit") as f32,
            dunst: e.zahl("raum.dunst") as f32,
            kerze: e.schalter("raum.kerze"),
            lampenfarbe: e.zahl("raum.lampenfarbe") as f32,
            qualitaet: Qualitaet::aus(e.auswahl("raum.qualitaet")),
        }
    }
}

type F = [f32; 3];

fn mische(a: F, b: F, t: f32) -> F {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}
fn mal(a: F, s: f32) -> F {
    [a[0] * s, a[1] * s, a[2] * s]
}
fn plus(a: F, b: F) -> F {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn hell(a: F) -> f32 {
    0.2126 * a[0] + 0.7152 * a[1] + 0.0722 * a[2]
}

/// Fertige Farben für den Shader.
#[derive(Clone, Copy, Debug)]
pub struct Himmel {
    /// Richtung zum Licht (Sonne, nachts Mond), für Schatten und Strahlen
    pub licht_richtung: F,
    pub licht_farbe: F,
    /// Richtung der sichtbaren Scheibe (Sonne) bzw. des Mondes
    pub sonne_richtung: F,
    pub sonne_scheibe: f32,
    pub mond_richtung: F,
    pub mond_scheibe: f32,
    pub zenit: F,
    pub horizont: F,
    /// Schein um die Sonne
    pub glut: F,
    /// Farbe des Dunsts draußen
    pub dunst: F,
    /// mittlere Strahldichte des Fensters, wie sie das Zimmer beleuchtet
    pub fensterlicht: F,
    pub sterne: f32,
    /// Laternen und Fenster in der Ferne 0 … 1
    pub laternen: f32,
    /// 0 = Tag, 1 = Nacht (Lampe, Belichtung)
    pub dunkel: f32,
}

/// (Uhr, Zenit, Horizont, Glut, Sonnenlicht, Höhe der Sonne in Grad)
type Stuetze = (f32, F, F, F, F, f32);

/// Stützpunkte des Tages. Das Fenster geht nach Westen: Sonne scheint nur nachmittags herein.
const TAG: [Stuetze; 13] = [
    (0.0, [0.0021, 0.0032, 0.0082], [0.0068, 0.0078, 0.0125], [0.0, 0.0, 0.0], [0.0; 3], -40.0),
    (5.2, [0.0024, 0.0036, 0.0090], [0.0080, 0.0088, 0.0135], [0.0, 0.0, 0.0], [0.0; 3], -14.0),
    (6.3, [0.0110, 0.0170, 0.0330], [0.0360, 0.0350, 0.0440], [0.020, 0.013, 0.012], [0.0; 3], -3.0),
    (7.2, [0.0380, 0.0480, 0.0660], [0.0950, 0.0860, 0.0850], [0.070, 0.045, 0.033], [0.0; 3], 6.0),
    (9.0, [0.0700, 0.0830, 0.1030], [0.1350, 0.1380, 0.1390], [0.020, 0.016, 0.012], [0.0; 3], 18.0),
    (12.5, [0.0800, 0.0960, 0.1190], [0.1500, 0.1540, 0.1540], [0.030, 0.024, 0.016], [0.0; 3], 30.0),
    (14.8, [0.0780, 0.0930, 0.1160], [0.1560, 0.1510, 0.1390], [0.090, 0.064, 0.036], [0.60, 0.44, 0.28], 21.0),
    (16.2, [0.0600, 0.0740, 0.1010], [0.1650, 0.1330, 0.0930], [0.210, 0.120, 0.047], [0.85, 0.50, 0.22], 10.0),
    (17.0, [0.0400, 0.0510, 0.0780], [0.1630, 0.0980, 0.0540], [0.270, 0.120, 0.036], [0.78, 0.34, 0.10], 4.2),
    (17.5, [0.0230, 0.0310, 0.0560], [0.1050, 0.0540, 0.0360], [0.170, 0.060, 0.020], [0.32, 0.10, 0.03], 0.8),
    (18.0, [0.0125, 0.0190, 0.0400], [0.0480, 0.0350, 0.0370], [0.060, 0.022, 0.013], [0.0; 3], -3.5),
    (18.6, [0.0062, 0.0104, 0.0245], [0.0195, 0.0205, 0.0300], [0.012, 0.006, 0.005], [0.0; 3], -8.0),
    (19.6, [0.0021, 0.0032, 0.0082], [0.0068, 0.0078, 0.0125], [0.0, 0.0, 0.0], [0.0; 3], -20.0),
];

/// Einheitsvektor aus Höhe und Azimut (0° = geradeaus durchs Fenster, negativ = links).
fn richtung(hoehe_grad: f32, azimut_grad: f32) -> F {
    let (h, a) = (hoehe_grad.to_radians(), azimut_grad.to_radians());
    [a.sin() * h.cos(), h.sin(), a.cos() * h.cos()]
}

/// Himmel zu einer Stimmung.
pub fn himmel(s: &Stimmung) -> Himmel {
    let uhr = s.uhr.rem_euclid(24.0);
    // Stützpunkte links und rechts der Uhrzeit (nach 19,6 Uhr bleibt es Nacht)
    let n = TAG.len();
    let i = (0..n).rev().find(|&i| TAG[i].0 <= uhr).unwrap_or(0);
    let (a, b, t) = if i + 1 < n { (&TAG[i], &TAG[i + 1], (uhr - TAG[i].0) / (TAG[i + 1].0 - TAG[i].0)) } else { (&TAG[n - 1], &TAG[n - 1], 0.0) };
    let mut zenit = mische(a.1, b.1, t);
    let mut horizont = mische(a.2, b.2, t);
    let mut glut = mische(a.3, b.3, t);
    let mut sonne = mische(a.4, b.4, t);
    let hoehe = a.5 + (b.5 - a.5) * t;
    // Wolken nehmen der Sonne Kraft und dem Himmel Farbe, Nebel noch mehr
    let bedeckt = glatt(0.35, 0.95, s.wolken).max(0.85 * s.nebel);
    let grau = |c: F, anteil: f32, dunkler: f32| {
        let h = hell(c);
        mal(mische(c, [h * 0.97, h, h * 1.05], anteil), dunkler)
    };
    zenit = grau(zenit, 0.55 * bedeckt, 1.0 + 0.10 * bedeckt - 0.25 * s.regen);
    horizont = grau(horizont, 0.60 * bedeckt, 1.0 - 0.15 * bedeckt - 0.25 * s.regen);
    glut = mal(glut, 1.0 - 0.80 * bedeckt);
    sonne = mal(sonne, (1.0 - bedeckt).powi(2) + 0.06 * (1.0 - s.regen));
    let tageshelle = hell(horizont).max(hell(zenit));
    let dunkel = 1.0 - glatt(0.012, 0.085, tageshelle);

    // Mond: steht ab der Dämmerung im Fenster, wandert über die Nacht langsam nach rechts
    let seit = (uhr - 18.0).rem_euclid(24.0);
    let mond_da = glatt(0.4, 1.8, seit) * (1.0 - glatt(10.6, 12.2, seit));
    let mond_richtung = richtung(8.5 + 5.0 * (seit / 11.0 * std::f32::consts::PI).sin(), -21.0 + 0.9 * seit);
    let mond_kraft = mond_da * (1.0 - 0.85 * bedeckt);
    // Sonnenlauf: von links oben nach rechts unten, Untergang mitten im Fenster
    let sonne_az = -41.0 + 9.2 * (uhr - 14.8);
    let sonne_richtung = richtung(hoehe, sonne_az);

    let sonnenschein = hell(sonne) > 1e-4;
    let (licht_richtung, licht_farbe) = if sonnenschein {
        // flache Sonne etwas angehoben, damit ihr Licht noch auf Tisch und Boden trifft
        (richtung(hoehe.max(5.5), sonne_az), sonne)
    } else {
        // Mondlicht fällt steiler ein, als der Mond steht: sonst läge sein Fleck hinter der Kamera
        (richtung(33.0, -17.0), mal([0.020, 0.027, 0.045], mond_kraft))
    };

    let dunst = plus(mische(horizont, zenit, 0.25), mal(glut, 0.12));
    // Das Auge passt sich an: gemessen am Himmel draußen darf das Zimmer heller sein als in echt
    let fensterlicht = mal(plus(plus(mal(zenit, 0.70), mal(horizont, 0.35)), mal(glut, 0.12)), 7.0 + 11.0 * dunkel);
    Himmel {
        licht_richtung,
        licht_farbe,
        sonne_richtung,
        sonne_scheibe: glatt(-1.5, 0.5, hoehe) * (1.0 - bedeckt).powf(1.5),
        mond_richtung,
        mond_scheibe: mond_da * (1.0 - 0.7 * bedeckt),
        zenit,
        horizont,
        glut,
        dunst,
        fensterlicht,
        sterne: glatt(0.75, 1.0, dunkel) * (1.0 - bedeckt),
        laternen: glatt(0.25, 0.55, dunkel),
        dunkel,
    }
}

/// Farbe eines Glühlichts der Farbtemperatur `k` (Kelvin), auf Grün = 0,72 bezogen – so bleibt die
/// Helligkeit beim Verstellen gleich. Näherung nach Planck für 1500 … 6000 K.
pub fn gluehfarbe(k: f32) -> F {
    let t = (k / 100.0).clamp(15.0, 60.0);
    let srgb = [1.0, (0.390_081_58 * t.ln() - 0.631_841_4).clamp(0.0, 1.0), if t <= 19.0 { 0.0 } else { (0.543_206_8 * (t - 10.0).ln() - 1.196_254_1).clamp(0.0, 1.0) }];
    let lin = srgb.map(|c: f32| if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) });
    // das Auge gewöhnt sich an die Lampe: halb so gelb, wie eine Kamera sie zeigen würde
    let lin = lin.map(|c| c.powf(0.72));
    mal(lin, 0.72 / hell(lin))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn der_tag_laeuft_ohne_spruenge() {
        let mut vorher = himmel(&Stimmung { uhr: 0.0, ..Default::default() });
        for i in 1..=2400 {
            let h = himmel(&Stimmung { uhr: i as f32 / 100.0, ..Default::default() });
            for (a, b) in [(h.zenit, vorher.zenit), (h.horizont, vorher.horizont), (h.fensterlicht, vorher.fensterlicht)] {
                assert!((hell(a) - hell(b)).abs() < 0.012, "Sprung bei {} Uhr", i as f32 / 100.0);
            }
            assert!(h.fensterlicht.iter().all(|x| x.is_finite() && *x >= 0.0));
            vorher = h;
        }
    }

    #[test]
    fn wechsel_beginnt_am_nachmittag_und_wird_dunkel() {
        assert!((uhr_im_wechsel(0.0, 20.0) - 15.7).abs() < 0.01);
        assert!((uhr_im_wechsel(20.0 * 60.0, 20.0) - 19.2).abs() < 0.05);
        let nacht = himmel(&Stimmung { uhr: uhr_im_wechsel(22.0 * 60.0, 20.0), ..Default::default() });
        assert!(nacht.dunkel > 0.95 && nacht.laternen > 0.95);
        let tag = himmel(&Stimmung { uhr: 15.7, ..Default::default() });
        assert!(tag.dunkel < 0.1);
    }

    #[test]
    fn der_erste_sonnenuntergang_ist_zu_sehen() {
        for minute in 8..=12 {
            let w = wechselhaft(minute as f32 * 60.0);
            assert!(w[0] < 0.55 && w[2] == 0.0, "Minute {minute}: {w:?}");
        }
    }

    #[test]
    fn wetter_bleibt_in_grenzen_und_regnet_auch_mal() {
        let mut nass = 0.0f32;
        for s in 0..6000 {
            for art in ["wechselhaft", "klar", "nebel", "regen"] {
                let w = wetter(art, s as f32);
                assert!(w.iter().all(|x| (0.0..=1.0).contains(x)), "{art} {s}: {w:?}");
            }
            nass = nass.max(wetter("wechselhaft", s as f32)[2]);
        }
        assert!(nass > 0.4);
    }

    #[test]
    fn warme_lampe_ist_roter_als_kalte() {
        let (w, k) = (gluehfarbe(2000.0), gluehfarbe(4000.0));
        assert!(w[0] / w[2].max(1e-3) > k[0] / k[2]);
    }
}

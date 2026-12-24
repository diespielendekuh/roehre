//! Bäume der Szene `herbst`: aus einer Handvoll Zahlen je Art gewachsen, mit echten Ästen und
//! einzelnen Blättern. Jede Ecke trägt mit, wie sie sich im Wind bewegt:
//!
//! * `wind`: Ausschlag des ganzen Baums in Metern bei vollem Wind (wächst mit der Höhe²),
//! * `phase` und `ast`: Takt und Ausschlag des Hauptastes, an dem sie hängt; alles an einem
//!   Hauptast schwingt gemeinsam, deshalb reißt nirgends etwas ab,
//! * `flattern`: eigenes Zittern (nur Blätter).

use super::draussen::{EckeA, NetzA};
use crate::geometrie::{add, cross, mul, norm, sub, V3};
use crate::texturen::Material;

/// Zufallszahlen mit fester Saat: derselbe Baum bei jedem Start.
pub struct Wuerfel(pub u32);

impl Wuerfel {
    pub fn w(&mut self) -> f32 {
        // xorshift32
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / 16_777_216.0
    }
    /// −1 … 1
    pub fn pm(&mut self) -> f32 {
        self.w() * 2.0 - 1.0
    }
}

/// Eine Baumart.
#[derive(Clone, Copy)]
pub struct Art {
    pub hoehe: f32,
    pub stamm: f32,
    /// Anteil der Höhe, ab dem Äste ansetzen
    pub krone_ab: f32,
    /// Äste am Stamm, Zweige je Ast, Reiser je Zweig
    pub zahl: [usize; 3],
    /// Länge der Hauptäste im Verhältnis zur Höhe, danach Verhältnis zum Elternast
    pub laenge: [f32; 3],
    /// Winkel der Hauptäste zum Stamm in Grad
    pub winkel: f32,
    /// > 0: Zweige hängen (Birke), < 0: streben nach oben
    pub haengen: f32,
    /// Blätter je Reis
    pub laub: usize,
    pub blatt: f32,
    /// Farben des Laubs (linear)
    pub farben: [V3; 4],
    pub rinde: Material,
}

/// Birke: schlank, helle Rinde, hängende Zweige, letztes gelbes Laub.
pub const BIRKE: Art = Art {
    hoehe: 7.4,
    stamm: 0.105,
    krone_ab: 0.30,
    zahl: [19, 7, 4],
    laenge: [0.27, 0.42, 0.50],
    winkel: 48.0,
    haengen: 0.42,
    laub: 9,
    blatt: 0.052,
    farben: [[0.42, 0.25, 0.035], [0.34, 0.17, 0.025], [0.26, 0.19, 0.045], [0.22, 0.10, 0.025]],
    rinde: Material::Birkenrinde,
};

/// Ahorn: breite Krone, rostrotes und braunes Laub, unten schon licht.
pub const AHORN: Art = Art {
    hoehe: 6.4,
    stamm: 0.17,
    krone_ab: 0.27,
    zahl: [15, 8, 5],
    laenge: [0.44, 0.44, 0.46],
    winkel: 58.0,
    haengen: -0.10,
    laub: 12,
    blatt: 0.085,
    farben: [[0.30, 0.085, 0.022], [0.36, 0.14, 0.025], [0.20, 0.060, 0.022], [0.17, 0.085, 0.035]],
    rinde: Material::Baumrinde,
};

/// Alter Baum, der sein Laub fast verloren hat.
pub const KAHL: Art = Art {
    hoehe: 7.0,
    stamm: 0.21,
    krone_ab: 0.24,
    zahl: [13, 9, 6],
    laenge: [0.46, 0.46, 0.44],
    winkel: 54.0,
    haengen: 0.02,
    laub: 2,
    blatt: 0.075,
    farben: [[0.19, 0.075, 0.028], [0.14, 0.070, 0.035], [0.16, 0.055, 0.022], [0.11, 0.060, 0.032]],
    rinde: Material::Baumrinde,
};

struct Bau<'a> {
    n: &'a mut NetzA,
    w: Wuerfel,
    art: Art,
    fuss: V3,
    neigung: V3,
}

#[derive(Clone, Copy)]
struct Takt {
    phase: f32,
    ast: f32,
}

impl Bau<'_> {
    fn schwanken(&self, y: f32) -> f32 {
        let h = ((y - self.fuss[1]) / self.art.hoehe).clamp(0.0, 1.3);
        0.085 * self.art.hoehe / 6.0 * h * h
    }

    /// Ein sich verjüngendes Rohr entlang `punkte`; Ausschlag des Astes je Ring in `takte`.
    fn rohr(&mut self, punkte: &[V3], radien: &[f32], takte: &[Takt], seiten: u32) {
        let start = self.n.ecken.len() as u32;
        let mut seite = norm(cross([0.3, 0.1, 0.95], norm(sub(punkte[1], punkte[0]))));
        let mut lauf = 0.0;
        for k in 0..punkte.len() {
            let a = punkte[k.saturating_sub(1)];
            let b = punkte[(k + 1).min(punkte.len() - 1)];
            let tang = norm(sub(b, a));
            let quer = cross(tang, seite);
            seite = norm(cross(quer, tang));
            let oben = cross(tang, seite);
            if k > 0 {
                let d = sub(punkte[k], punkte[k - 1]);
                lauf += (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            }
            for i in 0..=seiten {
                let w = i as f32 / seiten as f32 * std::f32::consts::TAU;
                let nn = add(mul(seite, w.cos()), mul(oben, w.sin()));
                self.n.ecken.push(EckeA {
                    lage: add(punkte[k], mul(nn, radien[k])),
                    normale: nn,
                    uv: [i as f32 / seiten as f32, lauf * 0.6],
                    material: self.art.rinde as u32,
                    wind: self.schwanken(punkte[k][1]),
                    licht: [0.6, 0.0, takte[k].phase, takte[k].ast],
                    ton: [1.0, 1.0, 1.0, 0.0],
                });
            }
        }
        let zeile = seiten + 1;
        for k in 0..punkte.len() as u32 - 1 {
            for i in 0..seiten {
                let a = start + k * zeile + i;
                self.n.indizes.extend_from_slice(&[a, a + 1, a + zeile + 1, a, a + zeile + 1, a + zeile]);
            }
        }
    }

    /// Ein Blatt: Raute aus zwei Dreiecken, längs der Mittelrippe leicht gefaltet.
    fn blatt(&mut self, p: V3, t: Takt) {
        let w = self.w.w() * std::f32::consts::TAU;
        let neig = -0.35 - 0.9 * self.w.w();
        let aus = norm([w.cos(), neig, w.sin()]);
        let seite = norm(cross(aus, norm([self.w.pm(), 1.0, self.w.pm()])));
        let auf = cross(seite, aus);
        let l = self.art.blatt * (0.7 + 0.6 * self.w.w());
        let b = l * 0.36;
        let farbe = self.art.farben[(self.w.w() * 4.0) as usize % 4];
        let hell = 0.65 + 0.7 * self.w.w();
        let ton = [farbe[0] * hell, farbe[1] * hell, farbe[2] * hell, 0.010 + 0.020 * self.w.w()];
        let start = self.n.ecken.len() as u32;
        let mitte = add(p, mul(aus, l * 0.45));
        for (q, x) in [(p, 0.0f32), (add(add(mitte, mul(seite, b)), mul(auf, b * 0.35)), 1.0), (add(p, mul(aus, l)), 0.0), (add(sub(mitte, mul(seite, b)), mul(auf, b * 0.35)), -1.0)] {
            self.n.ecken.push(EckeA {
                lage: q,
                normale: norm(add(auf, mul(seite, -0.5 * x))),
                uv: [w, 0.0],
                material: Material::Laub as u32,
                wind: self.schwanken(p[1]),
                licht: [0.6, 0.0, t.phase, t.ast],
                ton,
            });
        }
        self.n.indizes.extend_from_slice(&[start, start + 1, start + 2, start, start + 2, start + 3]);
    }

    /// Ein Ast der Stufe 1 (am Stamm) bis 3 (Reis mit Laub).
    #[allow(clippy::too_many_arguments)]
    fn ast(&mut self, start: V3, richtung: V3, laenge: f32, radius: f32, stufe: usize, basis: Takt, licht: f32) {
        let segmente = [8, 6, 4, 3][stufe];
        let seiten = [9, 5, 4, 3][stufe];
        let wackeln = [0.10, 0.16, 0.22, 0.20][stufe];
        let mut p = start;
        let mut d = richtung;
        let (mut punkte, mut radien, mut takte, mut richtungen) = (vec![p], vec![radius], vec![basis], vec![d]);
        for i in 1..=segmente {
            let s = i as f32 / segmente as f32;
            d = norm([
                d[0] + wackeln * self.w.pm(),
                d[1] + wackeln * self.w.pm() * 0.6 - self.art.haengen * 0.30 * stufe as f32 * s + 0.05,
                d[2] + wackeln * self.w.pm(),
            ]);
            p = add(p, mul(d, laenge / segmente as f32));
            punkte.push(p);
            radien.push(radius * (1.0 - 0.82 * s).max(0.12));
            takte.push(Takt { phase: basis.phase, ast: basis.ast + laenge * s * [0.0, 0.050, 0.075, 0.110][stufe] });
            richtungen.push(d);
        }
        self.rohr(&punkte, &radien, &takte, seiten);
        let an = |s: f32| -> (V3, V3, Takt, f32) {
            let k = (s * segmente as f32).min(segmente as f32 - 1e-3);
            let (i, f) = (k as usize, k.fract());
            let t = Takt { phase: basis.phase, ast: takte[i].ast + (takte[i + 1].ast - takte[i].ast) * f };
            (add(punkte[i], mul(sub(punkte[i + 1], punkte[i]), f)), richtungen[i + 1], t, radien[i] + (radien[i + 1] - radien[i]) * f)
        };
        if stufe == 3 {
            // unten in der Krone ist das Laub schon dünner
            let laub = (self.art.laub as f32 * (0.4 + 1.0 * licht) + self.w.w()) as usize;
            for _ in 0..laub {
                let (q, _, t, _) = an(0.15 + 0.85 * self.w.w());
                self.blatt(q, t);
            }
            return;
        }
        let zahl = self.art.zahl[stufe];
        let mut dreh = self.w.w() * std::f32::consts::TAU;
        for i in 0..zahl {
            let s = 0.22 + 0.76 * (i as f32 + 0.6 * self.w.w()) / zahl as f32;
            let (q, dd, t, r) = an(s.min(0.99));
            dreh += 2.4 + 0.5 * self.w.pm();
            let quer = norm(cross(dd, [0.21, 0.93, 0.30]));
            let hoch = cross(quer, dd);
            let ab = add(mul(quer, dreh.cos()), mul(hoch, dreh.sin()));
            let w = (0.75 + 0.35 * self.w.pm()).clamp(0.35, 1.1);
            let kind = norm(add(mul(dd, w.cos()), mul(ab, w.sin())));
            let l = laenge * self.art.laenge[stufe] * (1.15 - 0.55 * s) * (0.8 + 0.4 * self.w.w());
            self.ast(q, kind, l, (r * 0.62).min(radius * 0.5), stufe + 1, t, licht);
        }
    }

    fn stamm(&mut self) {
        let art = self.art;
        let segmente = 12usize;
        let (mut punkte, mut radien) = (Vec::new(), Vec::new());
        let mut p = self.fuss;
        let mut d = norm([self.neigung[0], 1.0, self.neigung[2]]);
        for i in 0..=segmente {
            let s = i as f32 / segmente as f32;
            punkte.push(p);
            // Wurzelanlauf unten, oben dünn auslaufend
            radien.push(art.stamm * ((1.0 - s).powf(0.8) * 0.94 + 0.06) * (1.0 + 0.6 * (1.0 - s * 14.0).max(0.0)));
            d = norm([d[0] + 0.07 * self.w.pm(), d[1] + 0.03, d[2] + 0.07 * self.w.pm()]);
            p = add(p, mul(d, art.hoehe / segmente as f32));
        }
        let takte = vec![Takt { phase: 0.0, ast: 0.0 }; punkte.len()];
        self.rohr(&punkte, &radien, &takte, 10);
        let mut dreh = self.w.w() * std::f32::consts::TAU;
        for i in 0..art.zahl[0] {
            let s0 = (i as f32 + 0.7 * self.w.w()) / art.zahl[0] as f32;
            let s = art.krone_ab + (0.98 - art.krone_ab) * s0;
            let k = s * segmente as f32;
            let (j, f) = ((k as usize).min(segmente - 1), k.fract());
            let q = add(punkte[j], mul(sub(punkte[j + 1], punkte[j]), f));
            dreh += 2.4 + 0.4 * self.w.pm();
            // unten flacher, oben steiler ansetzend; Krone unten und oben schmaler
            let winkel = (art.winkel * (1.15 - 0.75 * s0)).to_radians();
            let richtung = norm([dreh.cos() * winkel.sin(), winkel.cos(), dreh.sin() * winkel.sin()]);
            let form = (0.55 + 1.3 * s0 * (1.0 - s0) * 1.9).min(1.05) * (1.0 - 0.45 * s0 * s0);
            let l = art.hoehe * art.laenge[0] * form * (0.8 + 0.4 * self.w.w());
            let takt = Takt { phase: self.w.w() * std::f32::consts::TAU, ast: 0.0 };
            self.ast(q, richtung, l, (radien[j] * 0.5).min(art.stamm * 0.45), 1, takt, s0);
        }
    }
}

/// Pflanzt einen Baum bei `fuss`; `groesse` verkleinert oder vergrößert die Art, `fein` < 1
/// spart Zweige und Laub (für Bäume weiter hinten).
pub fn pflanzen(n: &mut NetzA, art: Art, fuss: V3, groesse: f32, fein: f32, saat: u32, neigung: V3) {
    let mut a = art;
    a.hoehe *= groesse;
    a.stamm *= groesse;
    let f = |z: usize| ((z as f32 * fein).round() as usize).max(3);
    a.zahl = [f(a.zahl[0]).max(7), f(a.zahl[1]), f(a.zahl[2])];
    if fein < 1.0 {
        // weniger, dafür größere Blätter: die Krone bleibt gleich dicht
        a.blatt *= 1.0 + 1.1 * (1.0 - fein);
        a.laub = ((a.laub as f32) * (0.6 + 0.4 * fein)).round().max(1.0) as usize;
    }
    let mut w = Wuerfel(saat.wrapping_mul(2_654_435_761) | 1);
    for _ in 0..4 {
        w.w();
    }
    Bau { n, w, art: a, fuss, neigung }.stamm();
}

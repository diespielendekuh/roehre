//! Was man in der Szene `herbst` durchs Fenster sieht: ein kleiner Park am Hang im Spätherbst.
//! Echte Geometrie bis etwa 24 m (Boden, Weg, Bäume, Laternen, Bank, Laub), dahinter malt der
//! Shader Waldränder, Dorf und Himmel aus der Blickrichtung.
//!
//! Der sichtbare Keil: vom Sessel aus sieht man bei z = 5 m etwa x −3,5 … −0,3, bei z = 10 m
//! etwa x −7 … −0,8. Dort steht, was wirken soll.

use super::baum::{self, Wuerfel};
use crate::geometrie::{norm, Netz, Trafo, V3};
use crate::texturen::Material::{self, *};

/// Ecke der Außenwelt (72 Byte).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct EckeA {
    pub lage: V3,
    pub normale: V3,
    pub uv: [f32; 2],
    pub material: u32,
    /// Ausschlag des ganzen Baums im Wind (m)
    pub wind: f32,
    /// (sichtbarer Himmel 0 … 1, Licht der Laternen, Takt des Hauptasts, sein Ausschlag in m)
    pub licht: [f32; 4],
    /// Farbton (rgb), Flattern (m)
    pub ton: [f32; 4],
}

#[derive(Default)]
pub struct NetzA {
    pub ecken: Vec<EckeA>,
    pub indizes: Vec<u32>,
}

impl NetzA {
    /// Übernimmt ein gewöhnliches Netz (steht still, ohne eigenen Farbton).
    pub fn aus(&mut self, n: &Netz) {
        let start = self.ecken.len() as u32;
        self.ecken.extend(n.ecken.iter().map(|e| EckeA { lage: e.lage, normale: e.normale, uv: e.uv, material: e.material, wind: 0.0, licht: [0.8, 0.0, 0.0, 0.0], ton: [1.0, 1.0, 1.0, 0.0] }));
        self.indizes.extend(n.indizes.iter().map(|i| i + start));
    }
}

/// Höhe des Bodens: vor dem Haus 0,6 m unter dem Zimmerboden, dann steigt der Hang.
pub fn boden(x: f32, z: f32) -> f32 {
    let t = ((z - 3.0) / 21.0).clamp(0.0, 1.0);
    let hang = -0.6 + 2.6 * t * t * (3.0 - 2.0 * t);
    hang + 0.10 * (x * 0.55 + z * 0.31).sin() * (0.3 + t) + 0.05 * (x * 1.7 - z * 0.9).sin() * t
}

/// Mittellinie des Wegs (x zu z): schwingt vom Haus aus nach links und kommt zurück.
pub fn weg(z: f32) -> f32 {
    -2.6 - 1.9 * ((z - 4.0) * 0.30).sin()
}

pub const WEG_BREITE: f32 = 0.75;

/// Laternen am Weg: Fuß.
pub fn laternen() -> [V3; 3] {
    [6.6f32, 11.6, 17.5].map(|z| {
        let x = weg(z) + if z < 10.0 { 1.35 } else { -1.25 };
        [x, boden(x, z), z]
    })
}

/// Höhe der Lichtquelle über dem Fuß der Laterne.
pub const LATERNE_LICHT: f32 = 2.86;

/// Laterne: Sockel, kannelierter Mast, Kopf aus vier Scheiben mit Haube.
fn laterne(n: &mut Netz, f: V3) {
    let t = Trafo::bei(f);
    n.drehkoerper(&t, &[(0.0, 0.0), (0.13, 0.0), (0.125, 0.06), (0.085, 0.10), (0.075, 0.42), (0.085, 0.45), (0.05, 0.52), (0.038, 0.80), (0.030, 2.55), (0.045, 2.57), (0.045, 2.61), (0.026, 2.64), (0.026, 2.68), (0.0, 2.68)], 12, Parkeisen, 1.0);
    let kopf = |y: f32| t.nach(&Trafo::bei([0.0, y, 0.0])).nach(&Trafo::dreh_y(0.5));
    // Glas: unten schmal, oben weit
    n.drehkoerper(&kopf(2.69), &[(0.085, 0.0), (0.135, 0.33)], 4, LaterneGlas, 1.0);
    n.drehkoerper(&kopf(2.67), &[(0.0, 0.0), (0.095, 0.0), (0.10, 0.02), (0.0, 0.021)], 4, Parkeisen, 1.0);
    n.drehkoerper(&kopf(3.02), &[(0.15, 0.0), (0.17, 0.015), (0.10, 0.11), (0.03, 0.17), (0.035, 0.20), (0.0, 0.235)], 4, Parkeisen, 1.0);
    // Streben an den vier Kanten
    for i in 0..4 {
        let w = 0.5 + i as f32 * std::f32::consts::FRAC_PI_2;
        let (s, c) = (-w.sin(), w.cos());
        n.rohr(&[[f[0] + 0.090 * c, f[1] + 2.69, f[2] + 0.090 * s], [f[0] + 0.141 * c, f[1] + 3.03, f[2] + 0.141 * s]], 0.008, 4, Parkeisen);
    }
}

/// Parkbank am Weg: Latten auf gusseisernen Wangen (Maße wie in der klassischen Szene).
fn bank(n: &mut Netz, fuss: V3, drehung: f32) {
    let t = Trafo::bei(fuss).nach(&Trafo::dreh_y(drehung));
    for z in [-0.15f32, -0.03, 0.09] {
        n.quader(&t.nach(&Trafo::bei([0.0, 0.45, z])), [0.80, 0.014, 0.05], 0.0, Parkholz, 3.0);
    }
    for y in [0.63f32, 0.77] {
        n.quader(&t.nach(&Trafo::bei([0.0, y, 0.19 + (y - 0.63) * 0.25])).nach(&Trafo::dreh_x(-0.25)), [0.80, 0.045, 0.013], 0.0, Parkholz, 3.0);
    }
    for x in [-0.70f32, 0.70] {
        n.quader(&t.nach(&Trafo::bei([x, 0.22, -0.16])), [0.022, 0.22, 0.022], 0.0, Parkeisen, 3.0);
        n.quader(&t.nach(&Trafo::bei([x, 0.41, 0.17])).nach(&Trafo::dreh_x(-0.12)), [0.022, 0.41, 0.022], 0.0, Parkeisen, 3.0);
        n.quader(&t.nach(&Trafo::bei([x, 0.425, 0.0])), [0.024, 0.02, 0.2], 0.0, Parkeisen, 3.0);
        n.quader(&t.nach(&Trafo::bei([x, 0.64, -0.02])), [0.028, 0.014, 0.19], 0.0, Parkeisen, 3.0);
    }
}

/// Alter Staketenzaun quer über den Hang: niedrige, leicht schiefe Latten.
fn zaun(n: &mut Netz, von: [f32; 2], bis: [f32; 2], w: &mut Wuerfel) {
    let (dx, dz) = (bis[0] - von[0], bis[1] - von[1]);
    let l = (dx * dx + dz * dz).sqrt();
    let dreh = (-dz).atan2(dx);
    let zahl = (l / 0.16) as i32;
    for i in 0..=zahl {
        let s = i as f32 / zahl as f32;
        let (x, z) = (von[0] + dx * s, von[1] + dz * s);
        let y = boden(x, z);
        let h = 0.40 + 0.025 * w.pm();
        if w.w() < 0.05 {
            continue; // fehlende Latte
        }
        n.quader(&Trafo::bei([x, y + h, z]).nach(&Trafo::dreh_y(dreh)).nach(&Trafo::dreh_z(0.05 * w.pm())), [0.030, h, 0.009], 0.0, Parkholz, 2.0);
    }
    for hoehe in [0.25f32, 0.62] {
        let punkte: Vec<V3> = (0..=8).map(|i| {
            let s = i as f32 / 8.0;
            let (x, z) = (von[0] + dx * s, von[1] + dz * s);
            [x, boden(x, z) + hoehe, z + 0.02]
        }).collect();
        n.rohr(&punkte, 0.018, 4, Parkholz);
    }
}

/// Laub am Boden: einzelne Blätter, dicht unter den Bäumen und am Wegrand.
fn laub_am_boden(n: &mut NetzA, baeume: &[V3], w: &mut Wuerfel) {
    let farben = [baum::AHORN.farben, baum::BIRKE.farben, baum::KAHL.farben].concat();
    let mut gelegt = 0;
    for _ in 0..30_000 {
        if gelegt >= 5200 {
            break;
        }
        let z = 2.0 + 15.0 * w.w().powf(1.35);
        let x = -0.42 * z + 3.4 * w.pm() * (0.4 + z * 0.10);
        let naehe = baeume.iter().map(|b| ((b[0] - x).powi(2) + (b[2] - z).powi(2)).sqrt()).fold(9.0f32, f32::min);
        let am_weg = (x - weg(z)).abs();
        let dichte = (1.15 - naehe / 3.2).max(0.10) * if am_weg < WEG_BREITE * 0.8 { 0.30 } else { 1.0 };
        if w.w() > dichte {
            continue;
        }
        gelegt += 1;
        let l = 0.055 + 0.055 * w.w();
        let p = [x, boden(x, z) + 0.008 + 0.012 * w.w(), z];
        let dreh = w.w() * std::f32::consts::TAU;
        let (s, c) = dreh.sin_cos();
        let kipp = 0.035 * w.pm();
        let f = farben[(w.w() * farben.len() as f32) as usize % farben.len()];
        let h = 0.45 + 0.65 * w.w();
        let ton = [f[0] * h, f[1] * h, f[2] * h, 0.0];
        let start = n.ecken.len() as u32;
        for (a, b, y) in [(-0.5f32, 0.0f32, 0.0f32), (0.05, 0.36, 0.3), (0.5, 0.0, 0.1), (0.05, -0.36, 0.3)] {
            let q = [p[0] + l * (a * c - b * s), p[1] + l * y * 0.4 + kipp * a, p[2] + l * (a * s + b * c)];
            n.ecken.push(EckeA { lage: q, normale: norm([0.25 * w.pm(), 1.0, 0.25 * w.pm()]), uv: [dreh, 1.0], material: Laub as u32, wind: 0.0, licht: [0.6, 0.0, 0.0, 0.0], ton });
        }
        n.indizes.extend_from_slice(&[start, start + 1, start + 2, start, start + 2, start + 3]);
    }
}

/// Der Park. Der Boden kommt zuerst (für das vorberechnete Licht unterteilt).
pub fn bauen() -> NetzA {
    let mut n = Netz::default();
    // Boden: nach hinten gröber (die Tiefe wächst quadratisch mit dem Parameter)
    n.gitter(&Trafo::bei([0.0; 3]), (110, 130), Herbstboden, 0.0, |s, q| {
        let z = 1.30 + 24.7 * q.powf(1.6);
        let breite = 5.0 + z * 0.62;
        let x = -0.36 * z + (s * 2.0 - 1.0) * breite;
        let e = 0.05;
        let dx = (boden(x + e, z) - boden(x - e, z)) / (2.0 * e);
        let dz = (boden(x, z + e) - boden(x, z - e)) / (2.0 * e);
        ([x, boden(x, z), z], norm([-dx, 1.0, -dz]), [x, z])
    });
    for f in laternen() {
        laterne(&mut n, f);
    }
    // Bank rechts am Weg, mit Blick auf ihn
    let bz = 8.3f32;
    let steigung: f32 = -1.9 * 0.30 * ((bz - 4.0) * 0.30).cos();
    let bx = weg(bz) + 1.45;
    bank(&mut n, [bx, boden(bx, bz) - 0.01, bz], std::f32::consts::FRAC_PI_2 + steigung.atan());
    let mut w = Wuerfel(77_123);
    zaun(&mut n, [-14.0, 20.5], [4.5, 18.8], &mut w);

    let mut a = NetzA::default();
    a.aus(&n);
    // (Art, x, z, Größe, Feinheit, Saat, Neigung)
    let baeume = [
        // vorn links: der Ahorn, dessen Zweige oben ins Fenster ragen
        (baum::AHORN, -3.75f32, 5.6f32, 0.98f32, 1.0f32, 11u32, [0.05f32, 0.0, -0.03]),
        // Birkenpaar in der Mitte
        (baum::BIRKE, -2.05, 9.6, 0.95, 1.0, 23, [0.03, 0.0, 0.0]),
        (baum::BIRKE, -1.35, 10.5, 0.80, 0.8, 31, [0.10, 0.0, 0.02]),
        // kahler alter Baum am Weg
        (baum::KAHL, -7.0, 13.2, 1.10, 0.75, 47, [0.04, 0.0, 0.0]),
        (baum::AHORN, -4.1, 15.4, 0.95, 0.60, 59, [-0.02, 0.0, 0.0]),
        (baum::KAHL, -1.2, 17.0, 1.05, 0.55, 61, [-0.05, 0.0, 0.0]),
        (baum::BIRKE, -9.6, 17.6, 1.00, 0.55, 71, [0.0, 0.0, 0.0]),
        (baum::AHORN, -11.2, 12.0, 1.05, 0.50, 83, [0.02, 0.0, 0.0]),
        (baum::AHORN, 0.9, 13.4, 0.90, 0.50, 89, [-0.04, 0.0, 0.0]),
        (baum::BIRKE, -6.0, 19.2, 0.95, 0.45, 97, [0.02, 0.0, 0.0]),
    ];
    let mut fuesse = Vec::new();
    for (art, x, z, groesse, fein, saat, neigung) in baeume {
        let fuss = [x, boden(x, z) - 0.05, z];
        fuesse.push(fuss);
        baum::pflanzen(&mut a, art, fuss, groesse, fein, saat, neigung);
    }
    laub_am_boden(&mut a, &fuesse, &mut w);
    a
}

/// Welche Materialien der Außenwelt Schatten werfen (Boden nicht: er liegt unter allem).
pub fn wirft_schatten(m: u32) -> bool {
    m != Material::Herbstboden as u32 && m != Material::LaterneGlas as u32
}

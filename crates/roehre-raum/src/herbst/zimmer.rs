//! Das Zimmer der Szene `herbst`: Fernseher, Tisch, Rekorder und was darauf liegt sind dieselben
//! Stücke wie in der klassischen Szene (`szene.rs`); neu sind das große Fenster links hinter
//! dem Fernseher, Vorhänge mit natürlichem Fall, Fensterbank mit Kerze und Trockenstrauß und ein
//! gedeckter Teppich.

use super::licht::Quellen;
use crate::geometrie::{add, mul, norm, Netz, Trafo, V3};
use crate::szene::{self, Konsole, BILD_MITTE, LAMPE};
use crate::texturen::Material::*;

/// Fensteröffnung in der Rückwand: x0, x1, y0, y1.
pub const FENSTER: [f32; 4] = [-2.02, -0.40, 0.86, 2.22];
/// Rückwand (Innenseite) und Ebene der Scheibe.
pub const WAND_Z: f32 = 1.05;
pub const SCHEIBE_Z: f32 = 1.16;
/// Docht der Kerze auf der Fensterbank.
pub const KERZE: V3 = [-0.70, 0.985, 1.01];
/// Tasse auf dem Tisch (Dampf steigt daraus auf), wie `szene::kleinkram` sie stellt.
pub fn tasse(format: f32, konsole: Konsole) -> V3 {
    let platz = szene::mehrbreite(format).max(0.0);
    if konsole == Konsole::Keine { [0.40 + platz, szene::TISCH_HOEHE + 0.088, -0.30] } else { [0.665 + platz, szene::TISCH_HOEHE + 0.088, -0.36] }
}

pub fn quellen(format: f32) -> Quellen {
    Quellen { lampe: LAMPE, fenster: [FENSTER[0], FENSTER[1], FENSTER[2], FENSTER[3], WAND_Z + 0.05], bild: BILD_MITTE, bild_halb: szene::bild_halb(format), kerze: KERZE }
}

pub fn bauen(format: f32, konsole: Konsole) -> Netz {
    let mut n = Netz::default();
    let platz = szene::mehrbreite(format).max(0.0);
    waende(&mut n);
    fenster(&mut n);
    vorhaenge(&mut n);
    fensterbank(&mut n);
    szene::heizkoerper(&mut n, FENSTER[0], FENSTER[1], WAND_Z);
    szene::bilderrahmen(&mut n, [0.72, 1.62, WAND_Z], [0.27, 0.27], 0.065);
    szene::tisch(&mut n, platz);
    szene::fernseher(&mut n, format);
    szene::videorekorder(&mut n, platz);
    szene::kleinkram(&mut n, platz, konsole);
    if konsole == Konsole::N64 {
        szene::konsole_n64(&mut n, platz);
    }
    szene::gummibaum(&mut n);
    szene::kabel(&mut n);
    szene::stehlampe(&mut n);
    szene::regal(&mut n);
    // Fein genug für das vorberechnete Licht: um den Fernseher 4,5 cm, zum Rand des Zimmers und
    // hinter der Kamera gröber. Blätter und Kleinteile sind schon fein.
    n.verfeinern(
        |p| {
            let d = ((p[0] - 0.0).powi(2) + (p[1] - 0.75).powi(2) + (p[2] - 0.1).powi(2)).sqrt();
            0.045 + 0.045 * (d - 0.8).max(0.0) + 0.12 * (-1.6 - p[2]).max(0.0)
        },
        |m| m == Blatt as u32 || m == Bildroehre as u32 || m == Scheibe as u32,
    );
    n
}

fn waende(n: &mut Netz) {
    use std::f32::consts::FRAC_PI_2;
    let (links, rechts, hinten, vorn, decke) = (-2.4f32, 2.4f32, WAND_Z, -4.6f32, 2.6f32);
    let mitte_z = (hinten + vorn) / 2.0;
    let boden = Trafo::bei([0.0, 0.0, mitte_z]).nach(&Trafo::dreh_x(FRAC_PI_2));
    n.flaeche(&boden, [(rechts - links) / 2.0, (hinten - vorn) / 2.0], Dielen, [0.0, 0.0, (rechts - links) / 1.6, (hinten - vorn) / 1.6]);
    n.flaeche(&Trafo::bei([0.0, 0.006, -0.42]).nach(&Trafo::dreh_x(FRAC_PI_2)), [1.42, 0.98], Herbstteppich, [0.0, 0.0, 1.0, 1.0]);
    // Rand des Teppichs: er liegt 6 mm auf
    n.quader(&Trafo::bei([0.0, 0.0028, -0.42]), [1.425, 0.003, 0.985], 0.0, Vorhang, 4.0);
    let [fx0, fx1, fy0, fy1] = FENSTER;
    let wand = |n: &mut Netz, x0: f32, x1: f32, y0: f32, y1: f32| {
        n.flaeche(&Trafo::bei([(x0 + x1) / 2.0, (y0 + y1) / 2.0, hinten]), [(x1 - x0) / 2.0, (y1 - y0) / 2.0], Tapete, [x0 / 1.2, -y1 / 1.2, (x1 - x0) / 1.2, (y1 - y0) / 1.2]);
    };
    wand(n, links, fx0, 0.0, decke);
    wand(n, fx1, rechts, 0.0, decke);
    wand(n, fx0, fx1, 0.0, fy0);
    wand(n, fx0, fx1, fy1, decke);
    n.flaeche(&Trafo::bei([links, decke / 2.0, mitte_z]).nach(&Trafo::dreh_y(-FRAC_PI_2)), [(hinten - vorn) / 2.0, decke / 2.0], Tapete, [0.0, 0.0, (hinten - vorn) / 1.2, decke / 1.2]);
    n.flaeche(&Trafo::bei([rechts, decke / 2.0, mitte_z]).nach(&Trafo::dreh_y(FRAC_PI_2)), [(hinten - vorn) / 2.0, decke / 2.0], Tapete, [0.0, 0.0, (hinten - vorn) / 1.2, decke / 1.2]);
    n.flaeche(&Trafo::bei([0.0, decke / 2.0, vorn]).nach(&Trafo::dreh_y(std::f32::consts::PI)), [(rechts - links) / 2.0, decke / 2.0], Tapete, [0.0, 0.0, (rechts - links) / 1.2, decke / 1.2]);
    n.flaeche(&Trafo::bei([0.0, decke, mitte_z]).nach(&Trafo::dreh_x(-FRAC_PI_2)), [(rechts - links) / 2.0, (hinten - vorn) / 2.0], Decke, [0.0, 0.0, 3.0, 3.0]);
    // Fußleisten, dazu eine schlichte Stuckleiste unter der Decke
    for (y, h, t, m) in [(0.045f32, 0.045f32, 0.009f32, RahmenHolz), (decke - 0.022, 0.022, 0.022, Decke)] {
        n.quader(&Trafo::bei([0.0, y, hinten - t]), [(rechts - links) / 2.0, h, t], 0.003, m, 2.0);
        n.quader(&Trafo::bei([links + t, y, mitte_z]), [t, h, (hinten - vorn) / 2.0], 0.003, m, 2.0);
        n.quader(&Trafo::bei([rechts - t, y, mitte_z]), [t, h, (hinten - vorn) / 2.0], 0.003, m, 2.0);
    }
}

/// Zweiflügeliges Holzfenster mit Oberlicht: Blendrahmen, Kämpfer, Flügel mit Sprosse, Griff.
fn fenster(n: &mut Netz) {
    let [fx0, fx1, fy0, fy1] = FENSTER;
    let (mx, my) = ((fx0 + fx1) / 2.0, (fy0 + fy1) / 2.0);
    let (hx, hy) = ((fx1 - fx0) / 2.0, (fy1 - fy0) / 2.0);
    let kaempfer = 1.80;
    // Laibung: verputzte Wandstärke ringsum
    let tief = 0.085;
    for x in [fx0 - 0.004, fx1 + 0.004] {
        n.quader(&Trafo::bei([x, my, WAND_Z + tief]), [0.004, hy + 0.008, tief], 0.0, Decke, 2.0);
    }
    n.quader(&Trafo::bei([mx, fy1 + 0.004, WAND_Z + tief]), [hx, 0.004, tief], 0.0, Decke, 2.0);
    let holz = |n: &mut Netz, x: f32, y: f32, bx: f32, by: f32, z: f32, t: f32| {
        n.quader(&Trafo::bei([x, y, z]), [bx, by, t], 0.006, Lack, 3.0);
    };
    let zr = SCHEIBE_Z;
    // Blendrahmen, Mittelpfosten, Kämpfer
    holz(n, mx, fy0 + 0.022, hx, 0.022, zr, 0.038);
    holz(n, mx, fy1 - 0.022, hx, 0.022, zr, 0.038);
    for x in [fx0 + 0.022, fx1 - 0.022] {
        holz(n, x, my, 0.022, hy, zr, 0.038);
    }
    holz(n, mx, my, 0.032, hy, zr, 0.042);
    holz(n, mx, kaempfer, hx, 0.030, zr, 0.044);
    // Flügel: innen aufgesetzte Rahmen, unten mit einer Sprosse
    for (x0, x1) in [(fx0 + 0.044, mx - 0.032), (mx + 0.032, fx1 - 0.044)] {
        let (cx, bx) = ((x0 + x1) / 2.0, (x1 - x0) / 2.0);
        for (y0, y1) in [(fy0 + 0.044, kaempfer - 0.030), (kaempfer + 0.030, fy1 - 0.044)] {
            let (cy, by) = ((y0 + y1) / 2.0, (y1 - y0) / 2.0);
            for sy in [-1.0f32, 1.0] {
                holz(n, cx, cy + sy * (by - 0.016), bx, 0.016, zr - 0.012, 0.022);
            }
            for sx in [-1.0f32, 1.0] {
                holz(n, cx + sx * (bx - 0.016), cy, 0.016, by, zr - 0.012, 0.022);
            }
        }
        holz(n, cx, 1.345, bx - 0.01, 0.010, zr - 0.004, 0.014);
    }
    // Fenstergriff (Olive) am Mittelpfosten
    let g = [mx, 1.33, zr - 0.046];
    n.quader(&Trafo::bei(g), [0.012, 0.045, 0.004], 0.003, Goldrahmen, 6.0);
    n.rohr(&[[g[0], g[1], g[2]], [g[0], g[1], g[2] - 0.035]], 0.007, 10, Goldrahmen);
    n.drehkoerper(&Trafo::bei([g[0], g[1] - 0.055, g[2] - 0.036]), &[(0.0, 0.0), (0.008, 0.006), (0.010, 0.03), (0.0075, 0.055), (0.009, 0.066), (0.0, 0.07)], 14, Goldrahmen, 1.0);
    // Scheibe: ein Rechteck über die ganze Öffnung (uv in Metern), Bild kommt aus dem
    // Außenpass, dazu Tropfen, Beschlag und Spiegelung
    n.gitter(&Trafo::bei([0.0; 3]), (1, 1), Scheibe, 0.0, |s, q| {
        let (x, y) = (fx0 + (fx1 - fx0) * s, fy1 - (fy1 - fy0) * q);
        ([x, y, zr], [0.0, 0.0, -1.0], [x, y])
    });
}

/// Fensterbank innen, darauf Kerze im Glas, Trockenstrauß in einer Vase, zwei Bücher.
fn fensterbank(n: &mut Netz) {
    let [fx0, fx1, fy0, _] = FENSTER;
    let mx = (fx0 + fx1) / 2.0;
    n.quader(&Trafo::bei([mx, fy0 - 0.014, WAND_Z - 0.01]), [(fx1 - fx0) / 2.0 + 0.07, 0.014, 0.125], 0.008, Tischholz, 1.6);
    // Kerze: Teller, Wachs mit eingesunkener Oberseite, Docht
    let k = [KERZE[0], fy0, KERZE[2]];
    n.drehkoerper(&Trafo::bei(k), &[(0.0, 0.0), (0.038, 0.0), (0.052, 0.008), (0.053, 0.011), (0.036, 0.006), (0.0, 0.005)], 28, Goldrahmen, 1.0);
    n.drehkoerper(&Trafo::bei([k[0], k[1] + 0.005, k[2]]), &[(0.0275, 0.0), (0.0275, 0.094), (0.0255, 0.098), (0.020, 0.097), (0.012, 0.092), (0.0, 0.091)], 28, Wachs, 1.0);
    n.rohr(&[[k[0], k[1] + 0.095, k[2]], [k[0] + 0.001, k[1] + 0.108, k[2]], [k[0] + 0.003, k[1] + 0.116, k[2]]], 0.0012, 5, Gummi);
    // Vase mit dürren Zweigen und ein paar letzten Blättern
    let v = [-1.66f32, fy0, 1.00f32];
    n.drehkoerper(&Trafo::bei(v), &[(0.0, 0.0), (0.030, 0.0), (0.046, 0.030), (0.050, 0.065), (0.036, 0.110), (0.019, 0.140), (0.018, 0.160), (0.024, 0.172), (0.021, 0.172), (0.0, 0.15)], 28, Keramik, 2.0);
    let mut zufall = 0x1234_5679u32;
    let mut w = move || {
        zufall ^= zufall << 13;
        zufall ^= zufall >> 17;
        zufall ^= zufall << 5;
        (zufall >> 8) as f32 / 16_777_216.0
    };
    for i in 0..7 {
        let dreh = i as f32 * 2.4 + w();
        let (hoehe, weit) = (0.26 + 0.16 * w(), 0.05 + 0.10 * w());
        let punkte: Vec<V3> = (0..=6)
            .map(|j| {
                let s = j as f32 / 6.0;
                let b = weit * s.powf(1.4);
                [v[0] + b * dreh.cos() + 0.006 * (s * 9.0 + dreh).sin(), v[1] + 0.13 + hoehe * s, v[2] + (b * dreh.sin()).min(0.10) * 0.7]
            })
            .collect();
        n.rohr(&punkte, 0.0014, 4, Rinde);
        for j in 2..=6 {
            // kleine Seitentriebe mit trockenen Kapseln
            let p = punkte[j];
            let d = dreh + j as f32 * 2.1;
            let q = add(p, [0.028 * d.cos(), 0.022, 0.018 * d.sin()]);
            n.rohr(&[p, add(p, [0.016 * d.cos(), 0.008, 0.010 * d.sin()]), q], 0.0009, 4, Rinde);
            n.drehkoerper(&Trafo::bei(q).nach(&Trafo::dreh_z(-0.6 * d.cos())), &[(0.0, -0.004), (0.0075, 0.003), (0.0085, 0.010), (0.004, 0.018), (0.0, 0.020)], 9, Trockenfrucht, 1.0);
        }
    }
    // Zwei Bücher, liegend, das obere schräg
    for (i, (zeile, dreh)) in [(1u32, 0.10f32), (3, -0.16)].into_iter().enumerate() {
        let t = Trafo::bei([-1.14, fy0 + 0.0135 + i as f32 * 0.027, 0.995]).nach(&Trafo::dreh_y(dreh));
        szene::videohuelle(n, &t, zeile);
    }
}

/// Zwei bodenlange Vorhänge an einer Holzstange: ungleich breite Falten, die nach unten
/// weiter werden und am Boden leicht aufstehen.
fn vorhaenge(n: &mut Netz) {
    let [fx0, fx1, _, fy1] = FENSTER;
    let z = WAND_Z - 0.175;
    let y = fy1 + 0.17;
    let (sx0, sx1) = (fx0 - 0.33, fx1 + 0.50);
    n.zylinder(&Trafo::bei([sx0, y, z]).nach(&Trafo::dreh_z(-std::f32::consts::FRAC_PI_2)), 0.014, sx1 - sx0, 14, RahmenHolz);
    for x in [sx0, sx1] {
        n.drehkoerper(&Trafo::bei([x, y - 0.026, z]), &[(0.0, 0.0), (0.014, 0.004), (0.026, 0.026), (0.014, 0.048), (0.0, 0.052)], 18, RahmenHolz, 1.0);
    }
    for x in [sx0 + 0.07, sx1 - 0.07] {
        n.quader(&Trafo::bei([x, y, (z + WAND_Z) / 2.0]), [0.008, 0.008, (WAND_Z - z) / 2.0], 0.003, RahmenHolz, 4.0);
    }
    for (seite, x0, breite) in [(0u32, sx0 + 0.02, 0.44f32), (1, fx1 - 0.10, 0.46)] {
        let oben = y - 0.022;
        let hoehe = oben - 0.012;
        let kn = seite as f32 * 2.7 + 0.4;
        let lage = move |s: f32, q: f32| -> V3 {
            // Falten: eine Grundwelle, deren Takt schwankt, dazu eine kleinere
            let takt = s * 8.0 + 0.35 * (s * 11.0 + kn).sin() + 0.12 * q * (s * 17.0 + kn).sin();
            let w = takt * std::f32::consts::TAU + kn;
            let tiefe = (0.022 + 0.020 * q) * (0.75 + 0.35 * (s * 23.0 + kn * 3.0).sin());
            let innen = if seite == 0 { s } else { 1.0 - s };
            let richtung = if seite == 0 { 1.0 } else { -1.0 };
            let auf = 0.05 * (q - 0.55).max(0.0) * innen;
            let x = x0 + s * breite + richtung * (0.035 * q * innen + auf) + 0.35 * tiefe * (w + 0.9).cos();
            [x, oben - q * hoehe, z + tiefe * w.sin() + 0.006 * (w * 2.0 + 0.7).sin() - 0.012 * q * q]
        };
        n.gitter(&Trafo::bei([0.0; 3]), (110, 26), Herbstvorhang, 1.0, |s, q| {
            let e = 1.5e-3;
            let (a, b) = (lage((s + e).min(1.0), q), lage((s - e).max(0.0), q));
            let (c, d) = (lage(s, (q + 0.01).min(1.0)), lage(s, (q - 0.01).max(0.0)));
            let mut nn = norm(crate::geometrie::cross(crate::geometrie::sub(a, b), crate::geometrie::sub(c, d)));
            if nn[2] > 0.0 {
                nn = mul(nn, -1.0);
            }
            (lage(s, q), nn, [s * 2.2, q * 3.4])
        });
    }
}

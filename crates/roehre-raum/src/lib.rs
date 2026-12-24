//! # roehre-raum
//!
//! Ein 3D-Vorführraum: ein Wohnzimmer der späten 80er bei Nacht, ein Röhrenfernseher mit
//! Holzfurnier auf einem Tisch, darauf das Spielbild mit Röhrensimulation. Er dient als
//! Prüfstein für den Flächen-Modus von roehre und als **Vorlage** für Spiele, die einen
//! Fernseher in einer 3D-Szene zeigen wollen (z. B. das „TV-Erlebnis“ im Mission:-Impossible-
//! Port).
//!
//! Stil: späte PS2-Zeit (Richtung Silent Hill 2): wenige Polygone, dichte, selbst erzeugte
//! Materialien, Nebel, Filmkorn, warmes Lampenlicht, das Bild als Lichtquelle im Raum. Alles
//! wird beim Start erzeugt (`szene.rs`, `texturen.rs`), es gibt keine Modell- oder
//! Bilddateien. Shader: `shader/eigen/raum/raum3d.wgsl` (mit naga nach HLSL/SPIR-V übertragbar).
//!
//! Ablauf je Bild:
//! 1. `Roehre::zeichne_flaeche` zeichnet das Röhrenbild ohne Maske in ein `FlaechenZiel`.
//! 2. [`Raum::zeichne`]: Schattenkarte, Szene (4-fach kantengeglättet, HDR), Nachbearbeitung.

pub mod geometrie;
mod gpu;
pub mod herbst;
pub mod klassisch;
mod rauschen;
pub mod szene;
pub mod tageslicht;
pub mod texturen;

pub use klassisch::shader_quelltext;
pub use tageslicht::{Qualitaet, Stimmung, Szenenart};

/// Kamera und Stimmung.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ansicht {
    pub auge: [f32; 3],
    pub ziel: [f32; 3],
    /// Senkrechter Blickwinkel in Grad
    pub blickwinkel: f32,
    /// Verschiebung des Bildausschnitts in normierten Bildkoordinaten (außermittige
    /// Projektion; 1 = halbe Fensterbreite bzw. -höhe)
    pub verschiebung: [f32; 2],
    /// Zeit in Sekunden (Vorhang, Flackern, Korn, Schwenk)
    pub zeit: f32,
    /// Helligkeit des Bildes auf der Röhre (1 = wie das Röhrenbild im flachen Modus; der Shader
    /// rechnet Belichtung und Tonwert des Raums heraus, siehe `bild_strahldichte`)
    pub bildschirm: f32,
    /// Helligkeit der Lampe
    pub lampe: f32,
    /// Flackern der Lampe 0 … 1
    pub flackern: f32,
    /// Nebeldichte je Meter
    pub nebel: f32,
    /// Stärke des Filmkorns 0 … 1
    pub korn: f32,
    /// Belichtung
    pub belichtung: f32,
    /// Tiefenunschärfe 0 … 1 (scharf ist der Fernseher)
    pub unschaerfe: f32,
    /// Glühen heller Stellen 0 … 1
    pub gluehen: f32,
    /// Texturen als Rohpixel (aus = bilinear geglättet)
    pub rohpixel: bool,
    /// Stärke der Vignette 0 … 1 (0 = aus)
    pub vignette: f32,
    /// Leben der Szene 0 … 1: Wolken ziehen, ab und zu ein Auto, Bäume im Wind (0 = still)
    pub leben: f32,
    /// Tageszeit, Wetter, Licht und Aufwand der Szene `herbst` (die klassische Szene liest das nicht)
    pub stimmung: Stimmung,
}

pub use szene::Konsole;
/// Kamera des Raums, wie sie die Optionen der Gruppe `raum` beschreiben (W-005).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kamera {
    /// 0 = weit (viel Raum), 0,5 = mittel (etwas Tisch), 1 = nah (Gerät füllt das Fenster)
    pub naehe: f32,
    /// −1 … 1: von links (−30°) über vorn bis von rechts (30°)
    pub blickwinkel: f32,
    /// Leichter, langsamer Schwenk an
    pub schwenk: bool,
    /// Stärke des Schwenks 0 … 1 (1 ≈ 6° zu jeder Seite)
    pub schwenk_staerke: f32,
    /// Lage des Geräts im Fenster: −1 am linken Rand, 0 Mitte, 1 am rechten Rand
    pub lage: f32,
    /// Seitenverhältnis des Bildes (Breite/Höhe), für das der Fernseher gebaut ist: 8:7, 4:3,
    /// 16:9 … Die Kamera richtet sich am Gerät aus, das mit dem Format breiter oder schmaler
    /// wird. Muss zum `Raum` passen (`Raum::neu_fuer`).
    pub bildformat: f32,
}

impl Default for Kamera {
    fn default() -> Self {
        Self { naehe: 0.75, blickwinkel: 0.0, schwenk: true, schwenk_staerke: 0.35, lage: 0.0, bildformat: szene::FORMAT_4_3 }
    }
}

impl Kamera {
    /// Liest die Optionen `raum.*` (fehlende Werte haben im Katalog ihre Standards).
    pub fn aus_einstellungen(e: &roehre_wgpu::Einstellungen) -> Self {
        Self {
            naehe: e.zahl("raum.naehe") as f32,
            blickwinkel: e.zahl("raum.blickwinkel") as f32,
            schwenk: e.auswahl("raum.schwenk") == "an",
            schwenk_staerke: e.zahl("raum.schwenk_staerke") as f32,
            lage: e.zahl("raum.lage") as f32,
            bildformat: szene::FORMAT_4_3,
        }
    }
}

/// Senkrechter Blickwinkel der Raumkamera in Grad.
const BLICKWINKEL: f32 = 38.0;
/// Rand links/rechts, der bei voller Verschiebung zum Fensterrand bleibt (Anteil der halben Breite).
const RAND_SEITE: f32 = 0.015;

/// Hüllquader des Fernsehers samt Füßen (Mitte, halbe Größe) – daran richtet sich die Kamera.
fn geraet(format: f32) -> ([f32; 3], [f32; 3]) {
    let h = 0.2625;
    ([0.0, szene::TISCH_HOEHE + h, 0.0], [szene::gehaeuse_halb(format), h, 0.205])
}

/// Hüllquader der Bildröhre mit einem schmalen Streifen Rahmen – Bezug der Stufe „ganz nah“.
fn bildkasten(format: f32) -> ([f32; 3], [f32; 3]) {
    let halb = szene::bild_halb(format);
    (szene::BILD_MITTE, [halb[0] + 0.02, halb[1] + 0.02, 0.03])
}

/// Ab dieser Nähe wechselt der Bezug der Kamera vom ganzen Gerät zum Bildschirm.
const NAH: f32 = 0.75;

/// Bezugskasten der Kamera und sein Anteil an der Fensterhöhe für eine Nähe 0 … 1:
/// weit (0) 24 %, mittel (0,5) 45 %, nah (0,75) 80 % des Geräts; darüber gleitet der Bezug
/// zum Bildschirm, bis bei „ganz nah“ (1) Bildschirm samt schmalem Rahmen 84 % der Höhe
/// einnimmt – oben und unten ist dann nur noch Gehäuse zu sehen.
fn bezug(naehe: f32, format: f32) -> ([f32; 3], [f32; 3], f32) {
    let (gm, gh) = geraet(format);
    if naehe <= NAH {
        let anteil = if naehe < 0.5 { 0.24 + (0.45 - 0.24) * naehe * 2.0 } else { 0.45 + (0.80 - 0.45) * (naehe - 0.5) / (NAH - 0.5) };
        return (gm, gh, anteil);
    }
    let t = (naehe - NAH) / (1.0 - NAH);
    let (bm, bh) = bildkasten(format);
    let l = |a: [f32; 3], b: [f32; 3]| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t];
    (l(gm, bm), l(gh, bh), 0.80 + (0.84 - 0.80) * t)
}

/// Projiziert einen Punkt (Spaltenmatrix wie im Shader) in normierte Bildkoordinaten.
fn projiziere(m: &Mat, p: [f32; 3]) -> [f32; 2] {
    let c = |r: usize| m[0][r] * p[0] + m[1][r] * p[1] + m[2][r] * p[2] + m[3][r];
    let w = c(3).max(1e-4);
    [c(0) / w, c(1) / w]
}

/// Grenzen eines Kastens im Bild (xmin, xmax, ymin, ymax) ohne Verschiebung.
fn grenzen(auge: [f32; 3], ziel: [f32; 3], seite: f32, kasten: ([f32; 3], [f32; 3])) -> [f32; 4] {
    let m = mal(&perspektive(BLICKWINKEL, seite, 0.03, 20.0), &blick(auge, ziel));
    let (mitte, halb) = kasten;
    let mut g = [f32::MAX, f32::MIN, f32::MAX, f32::MIN];
    for i in 0..8 {
        let p = [
            mitte[0] + if i & 1 == 0 { -halb[0] } else { halb[0] },
            mitte[1] + if i & 2 == 0 { -halb[1] } else { halb[1] },
            mitte[2] + if i & 4 == 0 { -halb[2] } else { halb[2] },
        ];
        let q = projiziere(&m, p);
        g = [g[0].min(q[0]), g[1].max(q[0]), g[2].min(q[1]), g[3].max(q[1])];
    }
    g
}

impl Ansicht {
    /// Ansicht aus der Kamera für ein Fenster mit Seitenverhältnis `seite` (Breite/Höhe).
    ///
    /// Die Nähe legt fest, welchen Anteil der Fensterhöhe das Gerät einnimmt (weit 24 %,
    /// mittel 45 %, nah 80 %; „ganz nah“ 84 % für den Bildschirm samt schmalem Rahmen, das
    /// Gehäuse reicht dann über den Fensterrand); ist das Fenster dafür zu schmal, wird so weit zurückgenommen,
    /// dass das Gerät in der Breite passt. Die Lage im Fenster entsteht durch Verschieben des
    /// Bildausschnitts (außermittige Projektion), nicht durch Drehen der Kamera: Blickwinkel
    /// und Form des Geräts bleiben gleich. Der Schwenk kreist um das Gerät und blickt immer auf
    /// seine Mitte; Abstand und Verschiebung bleiben dabei fest, das Gerät steht still im Bild.
    pub fn aus_kamera(k: &Kamera, zeit: f32, seite: f32) -> Self {
        let seite = seite.max(0.1);
        let naehe = k.naehe.clamp(0.0, 1.0);
        let (mitte, halb, anteil) = bezug(naehe, k.bildformat);
        let kasten = (mitte, halb);
        let gier = k.blickwinkel.clamp(-1.0, 1.0) * 30f32.to_radians();
        let hoehe = if naehe <= NAH { 14.0 + (5.0 - 14.0) * naehe / NAH } else { 5.0 - 2.0 * (naehe - NAH) / (1.0 - NAH) }.to_radians();
        let lage_auge = |d: f32, gier: f32, hoehe: f32| {
            [mitte[0] + d * gier.sin() * hoehe.cos(), mitte[1] + d * hoehe.sin(), mitte[2] - d * gier.cos() * hoehe.cos()]
        };
        // Abstand so wählen, dass das Gerät den gewünschten Anteil hat und in die Breite passt
        let t = (BLICKWINKEL.to_radians() / 2.0).tan();
        let mut d = halb[1] / (anteil * t);
        for _ in 0..6 {
            let g = grenzen(lage_auge(d, gier, hoehe), mitte, seite, kasten);
            let (h, b) = ((g[3] - g[2]) / 2.0, (g[1] - g[0]) / 2.0);
            d *= (h / anteil).max(b / (1.0 - RAND_SEITE));
        }
        // im Zimmer bleiben (vordere Wand bei z = −4,6, Seitenwände bei ±2,4)
        let d_max = ((mitte[2] + 4.3) / (gier.cos() * hoehe.cos()).max(0.1)).min(2.1 / (gier.sin().abs() * hoehe.cos()).max(1e-3));
        d = d.min(d_max);
        let g = grenzen(lage_auge(d, gier, hoehe), mitte, seite, kasten);
        let b = (g[1] - g[0]) / 2.0;
        let spiel = (1.0 - RAND_SEITE - b).max(0.0);
        let verschiebung = [k.lage.clamp(-1.0, 1.0) * spiel - (g[0] + g[1]) / 2.0, -(g[2] + g[3]) / 2.0];
        // Schwenk: nur die Lage des Auges ändert sich, der Blick bleibt auf der Gerätemitte
        let (gs, hs) = if k.schwenk {
            let s = k.schwenk_staerke.clamp(0.0, 1.0);
            (gier + s * 0.105 * (zeit * std::f32::consts::TAU / 40.0).sin(), hoehe + s * 0.012 * (zeit * std::f32::consts::TAU / 57.0).sin())
        } else {
            (gier, hoehe)
        };
        Self {
            auge: lage_auge(d, gs, hs),
            ziel: mitte,
            blickwinkel: BLICKWINKEL,
            verschiebung,
            zeit,
            bildschirm: 1.0,
            lampe: 2.6,
            flackern: 0.4,
            nebel: 0.10,
            korn: 0.35,
            belichtung: 2.6,
            unschaerfe: 0.3,
            gluehen: 0.5,
            rohpixel: false,
            vignette: 1.0,
            leben: 1.0,
            stimmung: Stimmung::default(),
        }
    }

    /// Ansicht aus allen Optionen der Gruppe `raum` (Kamera, Licht, Flackern, Korn).
    pub fn aus_einstellungen(e: &roehre_wgpu::Einstellungen, zeit: f32, seite: f32) -> Self {
        Self::aus_einstellungen_fuer(e, zeit, seite, szene::FORMAT_4_3)
    }

    /// Wie `aus_einstellungen`, für einen Raum mit einem Fernseher im Format `bildformat`
    /// (`Raum::neu_fuer`).
    pub fn aus_einstellungen_fuer(e: &roehre_wgpu::Einstellungen, zeit: f32, seite: f32, bildformat: f32) -> Self {
        let kamera = Kamera { bildformat: bildformat.clamp(1.0, 2.4), ..Kamera::aus_einstellungen(e) };
        let mut a = Self::aus_kamera(&kamera, zeit, seite);
        a.lampe *= e.zahl("raum.licht") as f32;
        a.bildschirm = e.zahl("raum.bildhelligkeit") as f32;
        a.flackern = e.zahl("raum.flackern") as f32;
        a.korn = e.zahl("raum.korn") as f32;
        a.unschaerfe = e.zahl("raum.unschaerfe") as f32;
        a.gluehen = e.zahl("raum.gluehen") as f32;
        a.rohpixel = e.schalter("raum.rohpixel");
        a.vignette = e.zahl("raum.vignette") as f32;
        a.leben = e.zahl("raum.leben") as f32;
        a.stimmung = Stimmung::aus_einstellungen(e, zeit);
        a
    }

    /// Kurzform: Kamera von vorn, mittig, für 16:9. `schwenk` 0 = still, sonst Stärke.
    pub fn sitzplatz(zeit: f32, naehe: f32, schwenk: f32) -> Self {
        let k = Kamera { naehe, schwenk: schwenk > 0.0, schwenk_staerke: schwenk.min(1.0), ..Kamera::default() };
        Self::aus_kamera(&k, zeit, 16.0 / 9.0)
    }
}

enum Innen {
    Klassisch(Box<klassisch::Raum>),
    Herbst(Box<herbst::Raum>),
}

/// Der Vorführraum. Welche Szene er zeigt, steht beim Bauen fest (`Raum::neu_szene`).
pub struct Raum(Innen);

macro_rules! szene_von {
    ($selbst:expr, $r:ident => $was:expr) => {
        match $selbst {
            Innen::Klassisch($r) => $was,
            Innen::Herbst($r) => $was,
        }
    };
}

impl Raum {
    /// Raum mit einem Fernseher für 4:3, ohne Konsole, in der Standardszene.
    pub fn neu(device: &wgpu::Device, queue: &wgpu::Queue, shader_ordner: &std::path::Path, format: wgpu::TextureFormat) -> std::io::Result<Self> {
        Self::neu_fuer(device, queue, shader_ordner, format, szene::FORMAT_4_3)
    }

    /// Der Raum mit einem Fernseher für ein Bild mit Seitenverhältnis `bildformat`
    /// (Breite/Höhe): 8:7 (SNES pixelgenau), 4:3, 16:9 oder dazwischen. Das Gerät behält seine
    /// Bauart, nur Röhre und Mantel sind breiter oder schmaler; Tisch und Gegenstände passen
    /// sich an. Die Kamera bekommt dasselbe Format (`Ansicht::aus_einstellungen_fuer`).
    pub fn neu_fuer(device: &wgpu::Device, queue: &wgpu::Queue, shader_ordner: &std::path::Path, format: wgpu::TextureFormat, bildformat: f32) -> std::io::Result<Self> {
        Self::neu_mit(device, queue, shader_ordner, format, bildformat, szene::Konsole::Keine)
    }

    /// Wie `neu_fuer`, dazu eine Spielkonsole mit Controller auf dem Tisch (Option
    /// `raum.konsole`; nur Geräte, die es wirklich gab).
    pub fn neu_mit(device: &wgpu::Device, queue: &wgpu::Queue, shader_ordner: &std::path::Path, format: wgpu::TextureFormat, bildformat: f32, konsole: szene::Konsole) -> std::io::Result<Self> {
        Self::neu_szene(device, queue, shader_ordner, format, bildformat, konsole, Szenenart::default())
    }

    /// Wie `neu_mit`, mit Wahl der Szene (Option `raum.szene`).
    pub fn neu_szene(device: &wgpu::Device, queue: &wgpu::Queue, shader_ordner: &std::path::Path, format: wgpu::TextureFormat, bildformat: f32, konsole: szene::Konsole, art: Szenenart) -> std::io::Result<Self> {
        Ok(Self(match art {
            Szenenart::Klassisch => Innen::Klassisch(Box::new(klassisch::Raum::neu_mit(device, queue, shader_ordner, format, bildformat, konsole)?)),
            Szenenart::Herbst => Innen::Herbst(Box::new(herbst::Raum::neu_mit(device, queue, shader_ordner, format, bildformat, konsole)?)),
        }))
    }

    /// Szene, mit der dieser Raum gebaut ist.
    pub fn szene(&self) -> Szenenart {
        match self.0 {
            Innen::Klassisch(_) => Szenenart::Klassisch,
            Innen::Herbst(_) => Szenenart::Herbst,
        }
    }

    /// Seitenverhältnis des Bildes, für das dieser Raum gebaut ist.
    pub fn bildformat(&self) -> f32 {
        szene_von!(&self.0, r => r.bildformat())
    }

    /// Die Konsole, mit der dieser Raum gebaut ist.
    pub fn konsole(&self) -> szene::Konsole {
        szene_von!(&self.0, r => r.konsole())
    }

    /// Zahl der Dreiecke der Szene.
    pub fn dreiecke(&self) -> u32 {
        szene_von!(&self.0, r => r.dreiecke())
    }

    /// Ersetzt das Bild im Rahmen an der Wand durch ein eigenes (RGBA8, sRGB, Zeile für Zeile),
    /// mittig quadratisch zugeschnitten.
    pub fn wandbild_setzen(&self, queue: &wgpu::Queue, rgba: &[u8], breite: u32, hoehe: u32) {
        szene_von!(&self.0, r => r.wandbild_setzen(queue, rgba, breite, hoehe));
    }

    /// Wartet auf das im Hintergrund gerechnete Licht (Prüfbilder, Aufnahmen); im Spiel nicht
    /// nötig, dort blendet es ein, sobald es fertig ist.
    pub fn warte_auf_licht(&mut self) {
        if let Innen::Herbst(r) = &mut self.0 {
            r.warte_auf_licht();
        }
    }

    /// Rendert den Raum in `ziel` (Größe `groesse`), mit dem Röhrenbild aus `flaeche`.
    #[allow(clippy::too_many_arguments)]
    pub fn zeichne(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        ziel: &wgpu::TextureView,
        groesse: (u32, u32),
        flaeche: &roehre_wgpu::FlaechenZiel,
        material: &roehre_wgpu::MaterialWerte,
        a: &Ansicht,
    ) {
        szene_von!(&mut self.0, r => r.zeichne(device, queue, encoder, ziel, groesse, flaeche, material, a));
    }
}

pub(crate) type Mat = [[f32; 4]; 4];

pub(crate) fn mal(a: &Mat, b: &Mat) -> Mat {
    let mut r = [[0.0; 4]; 4];
    for (c, spalte) in r.iter_mut().enumerate() {
        for (z, wert) in spalte.iter_mut().enumerate() {
            *wert = (0..4).map(|k| a[k][z] * b[c][k]).sum();
        }
    }
    r
}

pub(crate) fn blick(auge: [f32; 3], ziel: [f32; 3]) -> Mat {
    use geometrie::{cross, dot, norm, sub};
    // Die Szene ist so gebaut, dass +x beim Blick nach +z rechts liegt (linkshändig gedacht):
    // „rechts“ ist daher oben × vorn, nicht vorn × oben.
    let f = norm(sub(ziel, auge));
    let s = norm(cross([0.0, 1.0, 0.0], f));
    let u = cross(f, s);
    [
        [s[0], u[0], -f[0], 0.0],
        [s[1], u[1], -f[1], 0.0],
        [s[2], u[2], -f[2], 0.0],
        [-dot(s, auge), -dot(u, auge), dot(f, auge), 1.0],
    ]
}

pub(crate) fn perspektive(blickwinkel_grad: f32, seite: f32, nah: f32, fern: f32) -> Mat {
    let f = 1.0 / (blickwinkel_grad.to_radians() / 2.0).tan();
    [
        [f / seite, 0.0, 0.0, 0.0],
        [0.0, f, 0.0, 0.0],
        [0.0, 0.0, fern / (nah - fern), -1.0],
        [0.0, 0.0, nah * fern / (nah - fern), 0.0],
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Grenzen des Geräts im fertigen Bild (mit Verschiebung).
    fn im_bild(a: &Ansicht, seite: f32) -> [f32; 4] {
        im_bild_von(a, seite, geraet(szene::FORMAT_4_3))
    }

    fn im_bild_von(a: &Ansicht, seite: f32, kasten: ([f32; 3], [f32; 3])) -> [f32; 4] {
        let g = grenzen(a.auge, a.ziel, seite, kasten);
        [g[0] + a.verschiebung[0], g[1] + a.verschiebung[0], g[2] + a.verschiebung[1], g[3] + a.verschiebung[1]]
    }

    const FORMATE: [f32; 6] = [4.0 / 3.0, 16.0 / 10.0, 16.0 / 9.0, 21.0 / 9.0, 2.4, 32.0 / 9.0];

    #[test]
    fn geraet_wird_nie_abgeschnitten() {
        for seite in FORMATE {
            for naehe in [0.0, 0.25, 0.5, 0.75, 0.9, 1.0] {
                for blick in [-1.0, -0.5, 0.0, 0.5, 1.0] {
                    for lage in [-1.0, -0.5, 0.0, 0.5, 1.0] {
                        let k = Kamera { naehe, blickwinkel: blick, lage, schwenk: false, ..Kamera::default() };
                        // bis „nah“ das ganze Gerät, darüber mindestens der Bildschirm
                        let kasten = if naehe <= NAH { geraet(szene::FORMAT_4_3) } else { bildkasten(szene::FORMAT_4_3) };
                        let g = im_bild_von(&Ansicht::aus_kamera(&k, 0.0, seite), seite, kasten);
                        assert!(g[0] >= -1.0 + 1e-3 && g[1] <= 1.0 - 1e-3 && g[2] >= -1.0 && g[3] <= 1.0, "{seite} {naehe} {blick} {lage}: {g:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn naehe_bestimmt_den_anteil_der_hoehe() {
        // bei 16:9 von vorn: weit 24 %, mittel 45 %, nah 80 % der Fensterhöhe
        for (naehe, soll) in [(0.0, 0.24), (0.5, 0.45), (0.75, 0.80)] {
            let k = Kamera { naehe, schwenk: false, ..Kamera::default() };
            let g = im_bild(&Ansicht::aus_kamera(&k, 0.0, 16.0 / 9.0), 16.0 / 9.0);
            let anteil = (g[3] - g[2]) / 2.0;
            assert!((anteil - soll).abs() < 0.01, "{naehe}: {anteil}");
            assert!(((g[2] + g[3]) / 2.0).abs() < 1e-3, "senkrecht mittig");
        }
        // ganz nah: Bildschirm mit schmalem Rahmen 84 % der Höhe, das Gehäuse ragt hinaus
        let a = Ansicht::aus_kamera(&Kamera { naehe: 1.0, schwenk: false, ..Kamera::default() }, 0.0, 16.0 / 9.0);
        let b = im_bild_von(&a, 16.0 / 9.0, bildkasten(szene::FORMAT_4_3));
        assert!(((b[3] - b[2]) / 2.0 - 0.84).abs() < 0.01, "{b:?}");
        let g = im_bild(&a, 16.0 / 9.0);
        assert!(g[3] > 1.0 && g[2] < -1.0, "Gehäuse oben und unten angeschnitten: {g:?}");
    }

    #[test]
    fn lage_schiebt_bis_an_den_rand_ohne_blickwinkel_zu_aendern() {
        for seite in [16.0 / 9.0, 32.0 / 9.0] {
            let mitte = Ansicht::aus_kamera(&Kamera { naehe: NAH, schwenk: false, ..Kamera::default() }, 0.0, seite);
            for lage in [-1.0f32, 1.0] {
                let a = Ansicht::aus_kamera(&Kamera { naehe: NAH, lage, schwenk: false, ..Kamera::default() }, 0.0, seite);
                assert_eq!(a.auge, mitte.auge, "Kamera bleibt, nur der Ausschnitt wandert");
                let g = im_bild(&a, seite);
                let rand = if lage < 0.0 { g[0] + 1.0 } else { 1.0 - g[1] };
                assert!((rand - RAND_SEITE).abs() < 1e-3, "{seite} {lage}: {g:?}");
            }
        }
    }

    #[test]
    fn schwenk_haelt_das_geraet_an_seiner_stelle() {
        let k = Kamera { naehe: 0.8, lage: 0.6, schwenk: true, schwenk_staerke: 1.0, ..Kamera::default() };
        let seite = 16.0 / 9.0;
        let m = |a: &Ansicht| {
            let p = mal(&perspektive(BLICKWINKEL, seite, 0.03, 20.0), &blick(a.auge, a.ziel));
            let q = projiziere(&p, a.ziel);
            [q[0] + a.verschiebung[0], q[1] + a.verschiebung[1]]
        };
        let ruhe = m(&Ansicht::aus_kamera(&k, 0.0, seite));
        let mut auge_bewegt = 0.0f32;
        for zeit in [5.0, 10.0, 20.0, 31.0] {
            let a = Ansicht::aus_kamera(&k, zeit, seite);
            let q = m(&a);
            assert!((q[0] - ruhe[0]).abs() < 1e-4 && (q[1] - ruhe[1]).abs() < 1e-4, "Mitte wandert: {q:?} {ruhe:?}");
            auge_bewegt = auge_bewegt.max((a.auge[0] - Ansicht::aus_kamera(&k, 0.0, seite).auge[0]).abs());
        }
        assert!(auge_bewegt > 0.05, "Schwenk wirkt");
        let still = Kamera { schwenk: false, ..k };
        assert_eq!(Ansicht::aus_kamera(&still, 0.0, seite).auge, Ansicht::aus_kamera(&still, 17.0, seite).auge);
    }
}

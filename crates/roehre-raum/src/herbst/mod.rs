//! Die Szene `herbst`: ein Zimmer im Spätherbst. Links hinter dem Fernseher ein großes Fenster
//! auf einen Park mit Bäumen im Wind, rechts die Stehlampe; draußen wandert der Tag vom späten
//! Nachmittag in die Nacht, das Wetter wechselt (`tageslicht.rs`).
//!
//! Ablauf je Bild ([`Raum::zeichne`]):
//! 1. Schattenkarten: Lampe und Bildschirm einmal (die Möbel stehen still), Sonne/Mond je Bild
//!    (Bäume und Vorhang bewegen sich),
//! 2. der Blick nach draußen in eine eigene Textur mit verkleinerten Stufen,
//! 3. das Zimmer (4-fach kantengeglättet, HDR) samt Kerze, Dampf und Staub,
//! 4. Dunst mit Lichtstrahlen (ein Viertel der Auflösung), Glühen in fünf Stufen,
//! 5. Nachbearbeitung.
//!
//! Das zurückgeworfene Licht rechnet ein Hintergrundfaden (`licht.rs`); bis es da ist, zeichnet
//! der Raum mit einer Näherung und blendet dann in einer Sekunde über. [`Raum::warte_auf_licht`]
//! wartet darauf (Prüfbilder).
//!
//! Shader: `shader/eigen/raum/herbst_*.wgsl`.

pub mod baum;
pub mod draussen;
pub mod licht;
pub mod zimmer;

use std::sync::{Arc, Mutex};

use roehre_wgpu::{FlaechenZiel, MaterialWerte};

use crate::geometrie::{add, cross, dot, mul, norm, sub, Netz, V3};
use crate::gpu::*;
use crate::tageslicht::{gluehfarbe, himmel, Qualitaet};
use crate::{blick, mal, perspektive, szene, texturen, Ansicht, Mat};

const SCHATTEN: u32 = 2048;
/// Kantenlänge der Texturen in den Stufen `mittel` und `hoch`
const FEIN: u32 = 512;
const MASKE: wgpu::TextureFormat = wgpu::TextureFormat::R8Unorm;
/// Stufen des Glühens (1/4 … 1/64)
const GLUT_STUFEN: u32 = 5;
const AUSSEN_STUFEN: u32 = 6;
const WELT_BYTES: usize = 5 * 64 + 28 * 16;
const BLAETTER: u32 = 90;
const TROPFEN: u32 = 1600;
const TEILCHEN: u32 = 10 + 220;

/// Was der Hintergrundfaden liefert.
#[derive(Default)]
struct Ergebnis {
    innen: Option<Vec<u8>>,
    aussen: Option<Vec<u8>>,
    texturen: Option<Vec<(Stufen, Stufen)>>,
}

/// Die feinen Texturen (1024 statt 512). Sie kommen Ebene für Ebene auf die Grafikkarte: alles
/// auf einmal (184 MB samt Mip-Stufen) hielt das Spiel gemessen 888 ms an.
enum Fein {
    /// noch nicht angefordert (Aufwand `sparsam` bleibt bei den groben)
    Offen,
    /// der Hintergrundfaden rechnet
    InArbeit,
    /// wird hochgeladen, eine Ebene je Bild
    Laedt(Texturfelder, wgpu::Texture, std::collections::VecDeque<(u32, bool, Stufen)>),
    Fertig,
}

struct Ziele {
    groesse: (u32, u32),
    qualitaet: Qualitaet,
    farbe: wgpu::TextureView,
    aufgeloest: wgpu::TextureView,
    maske_viel: wgpu::TextureView,
    maske: wgpu::TextureView,
    tiefe: wgpu::TextureView,
    aussen_groesse: (u32, u32),
    aussen_viel: wgpu::TextureView,
    aussen_tiefe: wgpu::TextureView,
    aussen: wgpu::TextureView,
    aussen_stufen: Vec<wgpu::TextureView>,
    dunst: wgpu::TextureView,
    glut_stufen: Vec<wgpu::TextureView>,
    /// Bindungen, die nur an den Zielen hängen
    aussen_mips: Vec<wgpu::BindGroup>,
    hell: wgpu::BindGroup,
    ab: Vec<wgpu::BindGroup>,
    auf: Vec<wgpu::BindGroup>,
    nach: wgpu::BindGroup,
}

struct Pipelines {
    lampe_schatten: wgpu::RenderPipeline,
    vorlauf: wgpu::RenderPipeline,
    bild_schatten: wgpu::RenderPipeline,
    sonne_schatten: wgpu::RenderPipeline,
    park_sonnenschatten: wgpu::RenderPipeline,
    park_parkschatten: wgpu::RenderPipeline,
    himmel: wgpu::RenderPipeline,
    park: wgpu::RenderPipeline,
    fall: wgpu::RenderPipeline,
    regen: wgpu::RenderPipeline,
    spiegelkerze: wgpu::RenderPipeline,
    mip: wgpu::RenderPipeline,
    zimmer: wgpu::RenderPipeline,
    teilchen: wgpu::RenderPipeline,
    dunst: wgpu::RenderPipeline,
    hell: wgpu::RenderPipeline,
    ab: wgpu::RenderPipeline,
    auf: wgpu::RenderPipeline,
    nach: wgpu::RenderPipeline,
}

struct Layouts {
    welt: wgpu::BindGroupLayout,
    aussen: wgpu::BindGroupLayout,
    mip_aussen: wgpu::BindGroupLayout,
    zimmer: wgpu::BindGroupLayout,
    dunst: wgpu::BindGroupLayout,
    hell: wgpu::BindGroupLayout,
    mip: wgpu::BindGroupLayout,
    nach: wgpu::BindGroupLayout,
}

struct Texturfelder {
    farben_textur: wgpu::Texture,
    farben: wgpu::TextureView,
    eigenschaften: wgpu::TextureView,
}

/// Der Raum der Szene `herbst`.
pub struct Raum {
    bildformat: f32,
    konsole: szene::Konsole,
    ecken: wgpu::Buffer,
    licht: wgpu::Buffer,
    indizes: wgpu::Buffer,
    anzahl: u32,
    park_ecken: wgpu::Buffer,
    park_licht: wgpu::Buffer,
    park_indizes: wgpu::Buffer,
    park_anzahl: u32,
    uniform: wgpu::Buffer,
    material_puffer: wgpu::Buffer,
    felder: Texturfelder,
    kachel: wgpu::Sampler,
    rand: wgpu::Sampler,
    vergleich: wgpu::Sampler,
    lampenkarte: wgpu::TextureView,
    bildkarte: wgpu::TextureView,
    sonnenkarte: wgpu::TextureView,
    parkkarte: wgpu::TextureView,
    p: Pipelines,
    l: Layouts,
    ziele: Option<Ziele>,
    srgb: bool,
    karten_fertig: bool,
    ergebnis: Arc<Mutex<Ergebnis>>,
    faden: Mutex<Option<std::thread::JoinHandle<()>>>,
    /// Zeitpunkt (Szenenzeit), ab dem das vorberechnete Licht eingeblendet wird; None = fehlt
    licht_ab: Option<f32>,
    /// ohne Überblenden (nach `warte_auf_licht`)
    licht_sofort: bool,
    wandbild: Mutex<Option<Stufen>>,
    fein: Fein,
}

/// Quelltexte der drei Shader-Module (für eigene Backends übersetzbar): Zimmer, Außenwelt,
/// Nachbearbeitung.
pub fn shader_quelltexte(shader_ordner: &std::path::Path) -> std::io::Result<[String; 3]> {
    let lies = |n: &str| std::fs::read_to_string(shader_ordner.join(n));
    let gemeinsam = lies("eigen/raum/herbst_gemeinsam.wgsl")?;
    let maske = lies("eigen/flaeche/roehre_maske.wgsl")?;
    Ok([
        format!("{maske}\n{gemeinsam}\n{}", lies("eigen/raum/herbst_zimmer.wgsl")?),
        format!("{gemeinsam}\n{}", lies("eigen/raum/herbst_aussen.wgsl")?),
        format!("{gemeinsam}\n{}", lies("eigen/raum/herbst_nach.wgsl")?),
    ])
}

/// f32 → f16 (abgeschnitten, ohne Unterlaufbereich: kleinste Werte werden 0).
fn halb(x: f32) -> u16 {
    let b = x.to_bits();
    let vz = ((b >> 16) & 0x8000) as u16;
    let e = ((b >> 23) & 0xff) as i32 - 127 + 15;
    if e <= 0 {
        return vz;
    }
    if e >= 31 {
        return vz | 0x7bff;
    }
    vz | ((e as u16) << 10) | ((b >> 13) & 0x3ff) as u16
}

fn snorm(x: f32) -> u8 {
    (x.clamp(-1.0, 1.0) * 127.0).round() as i8 as u8
}

fn ecken_bytes(n: &Netz) -> Vec<u8> {
    let mut v = Vec::with_capacity(n.ecken.len() * 40);
    for e in &n.ecken {
        for f in e.lage.iter().chain(e.normale.iter()).chain(e.uv.iter()) {
            v.extend_from_slice(&f.to_le_bytes());
        }
        v.extend_from_slice(&e.material.to_le_bytes());
        v.extend_from_slice(&e.wind.to_le_bytes());
    }
    v
}

/// Ecken der Außenwelt, gepackt auf 32 Byte.
fn park_bytes(n: &draussen::NetzA) -> Vec<u8> {
    let mut v = Vec::with_capacity(n.ecken.len() * 32);
    for e in &n.ecken {
        for f in e.lage {
            v.extend_from_slice(&f.to_le_bytes());
        }
        v.extend([snorm(e.normale[0]), snorm(e.normale[1]), snorm(e.normale[2]), snorm(e.ton[3] / 0.032)]);
        for f in e.uv {
            v.extend_from_slice(&halb(f).to_le_bytes());
        }
        // Farbton als Wurzel: mehr Stufen im Dunkeln
        v.extend(e.ton[..3].iter().map(|x| (x.clamp(0.0, 1.0).sqrt() * 255.0).round() as u8));
        v.push(e.material as u8);
        for f in [e.wind, e.licht[2], e.licht[3], 0.0] {
            v.extend_from_slice(&halb(f).to_le_bytes());
        }
    }
    v
}

fn halb_bytes<'a>(werte: impl Iterator<Item = &'a f32>) -> Vec<u8> {
    werte.flat_map(|f| halb(*f).to_le_bytes()).collect()
}

fn u32_bytes(i: &[u32]) -> Vec<u8> {
    i.iter().flat_map(|i| i.to_le_bytes()).collect()
}

/// Sicht von Sonne oder Mond als Parallelprojektion um `mitte`.
fn licht_sicht(richtung: V3, mitte: V3, halb: f32, vor: f32, hinter: f32) -> Mat {
    let f = mul(richtung, -1.0);
    let s = norm(cross([0.0, 1.0, 0.0], f));
    let u = cross(f, s);
    let laenge = vor + hinter;
    [
        [s[0] / halb, u[0] / halb, f[0] / laenge, 0.0],
        [s[1] / halb, u[1] / halb, f[1] / laenge, 0.0],
        [s[2] / halb, u[2] / halb, f[2] / laenge, 0.0],
        [-dot(s, mitte) / halb, -dot(u, mitte) / halb, (vor - dot(f, mitte)) / laenge, 1.0],
    ]
}

impl Raum {
    pub fn bildformat(&self) -> f32 {
        self.bildformat
    }

    pub fn konsole(&self) -> szene::Konsole {
        self.konsole
    }

    /// Zahl der Dreiecke (Zimmer und Park).
    pub fn dreiecke(&self) -> u32 {
        (self.anzahl + self.park_anzahl) / 3
    }

    pub fn neu_mit(device: &wgpu::Device, queue: &wgpu::Queue, shader_ordner: &std::path::Path, format: wgpu::TextureFormat, bildformat: f32, konsole: szene::Konsole) -> std::io::Result<Self> {
        let bildformat = bildformat.clamp(1.0, 2.4);
        let quelltexte = shader_quelltexte(shader_ordner)?;
        // Geometrie, grobe Texturen und Pipelines gleichzeitig
        let (netz, park, ebenen, (l, p)) = std::thread::scope(|s| {
            let pl = s.spawn(|| pipelines(device, &quelltexte, format));
            let n = s.spawn(|| zimmer::bauen(bildformat, konsole));
            let p = s.spawn(draussen::bauen);
            let e = texturen::erzeugen_mit_stufen(&texturen::ALLE, texturen::GROESSE, false);
            (n.join().expect("Zimmer"), p.join().expect("Park"), e, pl.join().expect("Pipelines"))
        });
        let mittel: Vec<V3> = ebenen.iter().map(|e| texturen::mittel(&e.0[0])).collect();
        let felder = felder_anlegen(device, queue, ebenen);
        let puffer = |d: &[u8], usage| {
            let b = device.create_buffer(&wgpu::BufferDescriptor { label: Some("roehre-raum"), size: d.len() as u64, usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
            queue.write_buffer(&b, 0, d);
            b
        };
        let (vertex, index, uni) = (wgpu::BufferUsages::VERTEX, wgpu::BufferUsages::INDEX, wgpu::BufferUsages::UNIFORM);
        let ecken = puffer(&ecken_bytes(&netz), vertex);
        let licht_puffer = puffer(&vec![0u8; netz.ecken.len() * 24], vertex);
        let indizes = puffer(&u32_bytes(&netz.indizes), index);
        let anzahl = netz.indizes.len() as u32;
        let park_ecken = puffer(&park_bytes(&park), vertex);
        let park_licht = puffer(&halb_bytes(park.ecken.iter().flat_map(|e| &e.licht[..2])), vertex);
        let park_indizes = puffer(&u32_bytes(&park.indizes), index);
        let park_anzahl = park.indizes.len() as u32;

        let ergebnis = Arc::new(Mutex::new(Ergebnis::default()));
        let fach = ergebnis.clone();
        let faden = std::thread::Builder::new()
            .name("roehre-raum: Licht".into())
            .spawn(move || {
                let a = licht::aussen(&park);
                fach.lock().expect("Fach").aussen = Some(halb_bytes(a.iter().flatten()));
                drop(park);
                let l = licht::zimmer(&netz, &mittel, &zimmer::quellen(bildformat), 96);
                fach.lock().expect("Fach").innen = Some(halb_bytes(l.iter().flatten().flatten()));
            })
            .ok();

        let abtaster = |art, mips| {
            device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("roehre-raum"),
                address_mode_u: art,
                address_mode_v: art,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                anisotropy_clamp: mips,
                ..Default::default()
            })
        };
        let vergleich = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("roehre-raum: Schatten"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });
        let karte = || {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some("roehre-raum: Schattenkarte"),
                    size: wgpu::Extent3d { width: SCHATTEN, height: SCHATTEN, depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: TIEFE,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                })
                .create_view(&Default::default())
        };
        Ok(Self {
            bildformat,
            konsole,
            ecken,
            licht: licht_puffer,
            indizes,
            anzahl,
            park_ecken,
            park_licht,
            park_indizes,
            park_anzahl,
            uniform: puffer(&[0u8; WELT_BYTES], uni),
            material_puffer: puffer(&[0u8; 32], uni),
            felder,
            kachel: abtaster(wgpu::AddressMode::Repeat, 16),
            rand: abtaster(wgpu::AddressMode::ClampToEdge, 16),
            vergleich,
            lampenkarte: karte(),
            bildkarte: karte(),
            sonnenkarte: karte(),
            parkkarte: karte(),
            p,
            l,
            ziele: None,
            srgb: format.is_srgb(),
            karten_fertig: false,
            ergebnis,
            faden: Mutex::new(faden),
            licht_ab: None,
            licht_sofort: false,
            wandbild: Mutex::new(None),
            fein: Fein::Offen,
        })
    }

    /// Das nächste Bild wartet auf Licht und feine Texturen und zeigt sie ohne Überblenden (für
    /// Prüfbilder und Aufnahmen).
    pub fn warte_auf_licht(&mut self) {
        self.licht_sofort = true;
    }

    fn faden_abwarten(&self) {
        if let Some(f) = self.faden.lock().expect("Faden").take() {
            let _ = f.join();
        }
    }

    /// Ersetzt das Bild im Rahmen an der Wand (RGBA8, sRGB, Zeile für Zeile), mittig
    /// quadratisch zugeschnitten.
    pub fn wandbild_setzen(&self, queue: &wgpu::Queue, rgba: &[u8], breite: u32, hoehe: u32) {
        let daten = stufen(quadrat(rgba, breite, hoehe, FEIN), true);
        self.wandbild_schreiben(queue, &daten);
        *self.wandbild.lock().expect("Wandbild") = Some(daten);
    }

    fn wandbild_schreiben(&self, queue: &wgpu::Queue, daten: &[Vec<u8>]) {
        let t = &self.felder.farben_textur;
        let ab = if t.width() == FEIN { 0 } else { 1 };
        stufen_schreiben(queue, t, texturen::Material::Wandbild as u32, &daten[ab..]);
    }

    /// Übernimmt, was der Hintergrundfaden fertig hat.
    fn abholen(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, a: &Ansicht) {
        if self.licht_sofort {
            self.faden_abwarten();
        }
        let (innen, aussen) = {
            let Ok(mut e) = self.ergebnis.try_lock() else { return };
            (e.innen.take(), e.aussen.take())
        };
        if let Some(b) = innen {
            queue.write_buffer(&self.licht, 0, &b);
            self.licht_ab = Some(a.zeit);
        }
        if let Some(b) = aussen {
            queue.write_buffer(&self.park_licht, 0, &b);
        }
        // Sparsam bleibt bei den groben Texturen (46 statt 184 MB)
        if a.stimmung.qualitaet >= Qualitaet::Mittel && self.licht_ab.is_some() {
            self.feine_texturen(device, queue);
        }
    }

    fn feine_texturen(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        if matches!(self.fein, Fein::Offen) {
            let fach = self.ergebnis.clone();
            let faden = std::thread::Builder::new().name("roehre-raum: Texturen".into()).spawn(move || {
                let t = texturen::erzeugen_mit_stufen(&texturen::ALLE, FEIN, true);
                fach.lock().expect("Fach").texturen = Some(t);
            });
            *self.faden.lock().expect("Faden") = faden.ok();
            self.fein = Fein::InArbeit;
        }
        if matches!(self.fein, Fein::InArbeit) {
            if self.licht_sofort {
                self.faden_abwarten();
            }
            let fertig = self.ergebnis.try_lock().ok().and_then(|mut e| e.texturen.take());
            let Some(t) = fertig else { return };
            let zahl = t.len() as u32;
            let (farben_textur, farben) = feld_leer(device, FEIN, zahl, wgpu::TextureFormat::Rgba8UnormSrgb);
            let (eig_textur, eigenschaften) = feld_leer(device, FEIN, zahl, wgpu::TextureFormat::Rgba8Unorm);
            let stapel = t.into_iter().enumerate().flat_map(|(i, (f, e))| [(i as u32, true, f), (i as u32, false, e)]).collect();
            self.fein = Fein::Laedt(Texturfelder { farben_textur, farben, eigenschaften }, eig_textur, stapel);
        }
        if let Fein::Laedt(felder, eig_textur, stapel) = &mut self.fein {
            // Eine Ebene sind 5,6 MB; alle zusammen brauchen bei 60 Bildern gut eine Sekunde.
            let jetzt = if self.licht_sofort { stapel.len() } else { 1 };
            for (ebene, farbe, daten) in stapel.drain(..jetzt.min(stapel.len())) {
                stufen_schreiben(queue, if farbe { &felder.farben_textur } else { eig_textur }, ebene, &daten);
            }
            if stapel.is_empty() {
                let Fein::Laedt(felder, ..) = std::mem::replace(&mut self.fein, Fein::Fertig) else { unreachable!() };
                self.felder = felder;
                let bild = self.wandbild.lock().expect("Wandbild");
                if let Some(d) = bild.as_ref() {
                    self.wandbild_schreiben(queue, d);
                }
            }
        }
    }

    fn ziele_sichern(&mut self, device: &wgpu::Device, groesse: (u32, u32), q: Qualitaet) {
        if self.ziele.as_ref().is_some_and(|z| z.groesse == groesse && z.qualitaet == q) {
            return;
        }
        use wgpu::TextureUsages as U;
        let neu = |g: (u32, u32), format, proben, stufen, usage| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some("roehre-raum: Ziel"),
                size: wgpu::Extent3d { width: g.0.max(1), height: g.1.max(1), depth_or_array_layers: 1 },
                mip_level_count: stufen,
                sample_count: proben,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage,
                view_formats: &[],
            })
        };
        let sicht = |t: wgpu::Texture| t.create_view(&Default::default());
        let stufen = |t: &wgpu::Texture| -> Vec<wgpu::TextureView> { (0..t.mip_level_count()).map(|i| t.create_view(&wgpu::TextureViewDescriptor { base_mip_level: i, mip_level_count: Some(1), ..Default::default() })).collect() };
        let (nur, lesbar) = (U::RENDER_ATTACHMENT, U::RENDER_ATTACHMENT | U::TEXTURE_BINDING);
        // Der Blick nach draußen liegt hinter Glas und Unschärfe: 1080 Zeilen genügen
        let zeilen = match q {
            Qualitaet::Sparsam => 540,
            Qualitaet::Mittel => 1080,
            Qualitaet::Hoch => 1440,
        };
        let teiler = (groesse.1 as f32 / zeilen as f32).max(1.0);
        let ag = (((groesse.0 as f32 / teiler).round() as u32).max(1), ((groesse.1 as f32 / teiler).round() as u32).max(1));
        let a_stufen = AUSSEN_STUFEN.min(32 - ag.0.min(ag.1).leading_zeros());
        let aussen = neu(ag, HDR, 1, a_stufen, lesbar);
        let aussen_stufen = stufen(&aussen);
        let vg = (groesse.0.div_ceil(4), groesse.1.div_ceil(4));
        let glut = neu(vg, HDR, 1, GLUT_STUFEN.min(32 - vg.0.min(vg.1).max(1).leading_zeros()), lesbar);
        let glut_stufen = stufen(&glut);
        let aufgeloest = sicht(neu(groesse, HDR, 1, 1, lesbar));
        let maske = sicht(neu(groesse, MASKE, 1, 1, lesbar));
        let dunst = sicht(neu(vg, HDR, 1, 1, lesbar));
        let gruppe = |layout: &wgpu::BindGroupLayout, eintraege: &[(u32, wgpu::BindingResource)]| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("roehre-raum"),
                layout,
                entries: &eintraege.iter().map(|(b, r)| wgpu::BindGroupEntry { binding: *b, resource: r.clone() }).collect::<Vec<_>>(),
            })
        };
        let bild = |v| wgpu::BindingResource::TextureView(v);
        let glatt = wgpu::BindingResource::Sampler(&self.rand);
        let aussen_mips = aussen_stufen.windows(2).map(|p| gruppe(&self.l.mip_aussen, &[(6, bild(&p[0])), (7, glatt.clone())])).collect();
        let hell = gruppe(&self.l.hell, &[(1, bild(&aufgeloest))]);
        let ab = glut_stufen.windows(2).map(|p| gruppe(&self.l.mip, &[(1, bild(&p[0])), (2, glatt.clone())])).collect();
        let auf = glut_stufen.windows(2).map(|p| gruppe(&self.l.mip, &[(1, bild(&p[1])), (2, glatt.clone())])).collect();
        let nach = gruppe(
            &self.l.nach,
            &[(0, self.uniform.as_entire_binding()), (1, bild(&aufgeloest)), (2, glatt.clone()), (3, bild(&glut_stufen[0])), (4, bild(&dunst)), (5, bild(&maske))],
        );
        self.ziele = Some(Ziele {
            groesse,
            qualitaet: q,
            farbe: sicht(neu(groesse, HDR, PROBEN, 1, nur)),
            aufgeloest,
            maske_viel: sicht(neu(groesse, MASKE, PROBEN, 1, nur)),
            maske,
            tiefe: sicht(neu(groesse, TIEFE, PROBEN, 1, nur)),
            aussen_groesse: ag,
            aussen_viel: sicht(neu(ag, HDR, PROBEN, 1, nur)),
            aussen_tiefe: sicht(neu(ag, TIEFE, PROBEN, 1, nur)),
            aussen: sicht(aussen),
            aussen_stufen,
            dunst,
            glut_stufen,
            aussen_mips,
            hell,
            ab,
            auf,
            nach,
        });
    }

    /// Fenster im Bild (Pixel der Außentextur: x, y, Breite, Höhe) samt Rand für die Brechung in
    /// den Tropfen; None = nicht im Bild.
    fn fensterausschnitt(ansicht: &Mat, g: (u32, u32)) -> Option<[u32; 4]> {
        let [x0, x1, y0, y1] = zimmer::FENSTER;
        let mut b = [f32::MAX, f32::MIN, f32::MAX, f32::MIN];
        for (x, y) in [(x0, y0), (x1, y0), (x0, y1), (x1, y1)] {
            let p = [x, y, zimmer::SCHEIBE_Z];
            let c = |r: usize| ansicht[0][r] * p[0] + ansicht[1][r] * p[1] + ansicht[2][r] * p[2] + ansicht[3][r];
            let w = c(3);
            if w < 0.05 {
                return Some([0, 0, g.0, g.1]);
            }
            let (u, v) = (c(0) / w * 0.5 + 0.5, 0.5 - c(1) / w * 0.5);
            b = [b[0].min(u), b[1].max(u), b[2].min(v), b[3].max(v)];
        }
        let (rx, ry) = (0.05, 0.05);
        let p = |x: f32, n: u32| (x.clamp(0.0, 1.0) * n as f32).round() as u32;
        let (xa, xb, ya, yb) = (p(b[0] - rx, g.0), p(b[1] + rx, g.0), p(b[2] - ry, g.1), p(b[3] + ry, g.1));
        (xb > xa && yb > ya && b[1] > 0.0 && b[0] < 1.0 && b[3] > 0.0 && b[2] < 1.0).then_some([xa, ya, xb - xa, yb - ya])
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
        flaeche: &FlaechenZiel,
        material: &MaterialWerte,
        a: &Ansicht,
    ) {
        self.abholen(device, queue, a);
        let st = a.stimmung;
        self.ziele_sichern(device, groesse, st.qualitaet);
        let seite = groesse.0 as f32 / groesse.1.max(1) as f32;
        let mut projektion = perspektive(a.blickwinkel, seite, 0.03, 60.0);
        projektion[2][0] = -a.verschiebung[0];
        projektion[2][1] = -a.verschiebung[1];
        let ansicht = mal(&projektion, &blick(a.auge, a.ziel));
        let bild_halb = szene::bild_halb(self.bildformat);
        let anteil_licht = match self.licht_ab {
            None => 0.0,
            Some(_) if self.licht_sofort => 1.0,
            Some(ab) => ((a.zeit - ab).abs()).min(1.0),
        };
        let h = himmel(&st);
        self.werte_schreiben(queue, a, &ansicht, &h, seite, groesse, flaeche, anteil_licht);
        let mut mw = *material;
        mw.seitenverhaeltnis = bild_halb[0] / bild_halb[1];
        queue.write_buffer(&self.material_puffer, 0, &mw.als_bytes());

        let z = self.ziele.as_ref().expect("gesichert");
        let bild = |v| wgpu::BindingResource::TextureView(v);
        let abt = |s| wgpu::BindingResource::Sampler(s);
        let gruppe = |layout: &wgpu::BindGroupLayout, eintraege: &[(u32, wgpu::BindingResource)]| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("roehre-raum"),
                layout,
                entries: &eintraege.iter().map(|(b, r)| wgpu::BindGroupEntry { binding: *b, resource: r.clone() }).collect::<Vec<_>>(),
            })
        };
        let welt = self.uniform.as_entire_binding();
        let nur_welt = gruppe(&self.l.welt, &[(0, welt.clone())]);

        // 1. Schattenkarten
        let karte = |encoder: &mut wgpu::CommandEncoder, ziel: &wgpu::TextureView, innen: Option<&wgpu::RenderPipeline>, aussen: Option<&wgpu::RenderPipeline>| {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("roehre-raum: Schatten"),
                color_attachments: &[],
                depth_stencil_attachment: Some(tiefenziel(ziel, wgpu::StoreOp::Store)),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_bind_group(0, &nur_welt, &[]);
            if let Some(p) = innen {
                pass.set_pipeline(p);
                self.innen_zeichnen(&mut pass);
            }
            if let Some(p) = aussen {
                pass.set_pipeline(p);
                self.park_zeichnen(&mut pass);
            }
        };
        if !self.karten_fertig {
            karte(encoder, &self.lampenkarte, Some(&self.p.lampe_schatten), None);
            karte(encoder, &self.bildkarte, Some(&self.p.bild_schatten), None);
        }
        let ausschnitt = Self::fensterausschnitt(&ansicht, z.aussen_groesse);
        karte(encoder, &self.sonnenkarte, Some(&self.p.sonne_schatten), Some(&self.p.park_sonnenschatten));

        // 2. Draußen
        if let Some([x, y, w, ho]) = ausschnitt {
            karte(encoder, &self.parkkarte, None, Some(&self.p.park_parkschatten));
            let g = gruppe(
                &self.l.aussen,
                &[(0, welt.clone()), (1, bild(&self.felder.farben)), (2, bild(&self.felder.eigenschaften)), (3, abt(&self.kachel)), (4, bild(&self.parkkarte)), (5, abt(&self.vergleich))],
            );
            {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("roehre-raum: draußen"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &z.aussen_viel,
                        depth_slice: None,
                        resolve_target: Some(&z.aussen_stufen[0]),
                        ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Discard },
                    })],
                    depth_stencil_attachment: Some(tiefenziel(&z.aussen_tiefe, wgpu::StoreOp::Discard)),
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                pass.set_scissor_rect(x, y, w, ho);
                pass.set_bind_group(0, &g, &[]);
                pass.set_pipeline(&self.p.park);
                self.park_zeichnen(&mut pass);
                pass.set_pipeline(&self.p.fall);
                pass.draw(0..6, 0..BLAETTER);
                // Himmel zuletzt: nur, wo nichts davor steht
                pass.set_pipeline(&self.p.himmel);
                pass.draw(0..3, 0..1);
                if st.regen > 0.01 {
                    pass.set_pipeline(&self.p.regen);
                    pass.draw(0..6, 0..TROPFEN);
                }
                if st.kerze {
                    pass.set_pipeline(&self.p.spiegelkerze);
                    pass.draw(0..6, 0..1);
                }
            }
            for (g, v) in z.aussen_mips.iter().zip(&z.aussen_stufen[1..]) {
                voll(encoder, v, &self.p.mip, g, false);
            }
        }

        // 3. Zimmer
        let zg = gruppe(
            &self.l.zimmer,
            &[
                (0, welt.clone()),
                (1, self.material_puffer.as_entire_binding()),
                (2, bild(&self.felder.farben)),
                (3, bild(&self.felder.eigenschaften)),
                (4, abt(&self.kachel)),
                (5, bild(&flaeche.ansicht_srgb)),
                (6, abt(&self.rand)),
                (7, bild(&self.lampenkarte)),
                (8, abt(&self.vergleich)),
                (9, bild(&self.bildkarte)),
                (10, bild(&self.sonnenkarte)),
                (11, bild(&z.aussen)),
            ],
        );
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("roehre-raum: Vorlauf"),
                color_attachments: &[],
                depth_stencil_attachment: Some(tiefenziel(&z.tiefe, wgpu::StoreOp::Store)),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_bind_group(0, &nur_welt, &[]);
            pass.set_pipeline(&self.p.vorlauf);
            self.innen_zeichnen(&mut pass);
        }
        {
            let farbziel = |view, aufgeloest| {
                Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: Some(aufgeloest),
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Discard },
                })
            };
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("roehre-raum: Zimmer"),
                color_attachments: &[farbziel(&z.farbe, &z.aufgeloest), farbziel(&z.maske_viel, &z.maske)],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &z.tiefe,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Discard }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_bind_group(0, &zg, &[]);
            pass.set_pipeline(&self.p.zimmer);
            self.innen_zeichnen(&mut pass);
            pass.set_pipeline(&self.p.teilchen);
            pass.draw(0..6, 0..TEILCHEN);
        }

        // 4. Dunst und Glühen
        let dg = gruppe(
            &self.l.dunst,
            &[
                (0, welt),
                (1, bild(&z.aufgeloest)),
                (2, abt(&self.rand)),
                (6, bild(&self.sonnenkarte)),
                (7, abt(&self.vergleich)),
                (8, bild(&self.lampenkarte)),
                (9, bild(&flaeche.ansicht_srgb)),
            ],
        );
        voll(encoder, &z.dunst, &self.p.dunst, &dg, false);
        voll(encoder, &z.glut_stufen[0], &self.p.hell, &z.hell, false);
        for (g, v) in z.ab.iter().zip(&z.glut_stufen[1..]) {
            voll(encoder, v, &self.p.ab, g, false);
        }
        for (g, v) in z.auf.iter().zip(&z.glut_stufen).rev() {
            voll(encoder, v, &self.p.auf, g, true);
        }


        // 5. Nachbearbeitung
        voll(encoder, ziel, &self.p.nach, &z.nach, false);
        self.karten_fertig = true;
    }

    fn innen_zeichnen(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_vertex_buffer(0, self.ecken.slice(..));
        pass.set_vertex_buffer(1, self.licht.slice(..));
        pass.set_index_buffer(self.indizes.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..self.anzahl, 0, 0..1);
    }

    fn park_zeichnen(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_vertex_buffer(0, self.park_ecken.slice(..));
        pass.set_vertex_buffer(1, self.park_licht.slice(..));
        pass.set_index_buffer(self.park_indizes.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..self.park_anzahl, 0, 0..1);
    }

    #[allow(clippy::too_many_arguments)]
    fn werte_schreiben(&self, queue: &wgpu::Queue, a: &Ansicht, ansicht: &Mat, h: &crate::tageslicht::Himmel, seite: f32, groesse: (u32, u32), flaeche: &FlaechenZiel, anteil_licht: f32) {
        let st = a.stimmung;
        let t = a.zeit;
        let mut w: Vec<f32> = Vec::with_capacity(WELT_BYTES / 4);
        w.extend(ansicht.iter().flatten());
        let lampe_sicht = mal(&perspektive(135.0, 1.0, 0.08, 8.0), &blick(szene::LAMPE, [-0.2, 0.75, -0.1]));
        w.extend(lampe_sicht.iter().flatten());
        let m = szene::BILD_MITTE;
        let bild_sicht = mal(&perspektive(150.0, 1.0, 0.02, 6.0), &blick(m, [m[0], m[1], m[2] - 1.0]));
        w.extend(bild_sicht.iter().flatten());
        let [fx0, fx1, fy0, fy1] = zimmer::FENSTER;
        let fenster = [(fx0 + fx1) / 2.0, (fy0 + fy1) / 2.0, zimmer::WAND_Z];
        // Ins Zimmer kommt nur, was durchs Fenster passt: die Karte muss nicht weiter reichen
        w.extend(licht_sicht(h.licht_richtung, fenster, 1.12, 26.0, 7.0).iter().flatten());
        w.extend(licht_sicht(h.licht_richtung, [-3.6, 1.6, 9.5], 9.5, 26.0, 14.0).iter().flatten());
        w.extend([a.auge[0], a.auge[1], a.auge[2], t]);
        let vorn = norm(sub(a.ziel, a.auge));
        let rechts = norm(cross([0.0, 1.0, 0.0], vorn));
        let oben = cross(vorn, rechts);
        let tan = (a.blickwinkel.to_radians() / 2.0).tan();
        w.extend([rechts[0], rechts[1], rechts[2], tan * seite]);
        w.extend([oben[0], oben[1], oben[2], tan]);
        w.extend([vorn[0], vorn[1], vorn[2], 0.0]);
        w.extend([a.verschiebung[0], a.verschiebung[1], groesse.0 as f32, groesse.1 as f32]);
        // Lampe: tags gedimmt, in der Dämmerung kommt sie langsam; Flackern wie altes Netz
        let flackern = 1.0 - a.flackern * (0.035 * (t * 7.3).sin() * (t * 2.1).sin() + 0.020 * ((t * 13.0).sin() * (t * 5.3 + 1.0).sin()).powi(3));
        let staerke = a.lampe * 0.62 * (0.50 + 0.50 * h.dunkel);
        w.extend([szene::LAMPE[0], szene::LAMPE[1], szene::LAMPE[2], staerke]);
        let lf = mul(gluehfarbe(st.lampenfarbe), staerke * flackern);
        w.extend([lf[0], lf[1], lf[2], 0.0]);
        w.extend([m[0], m[1], m[2], a.bildschirm]);
        let bh = szene::bild_halb(self.bildformat);
        w.extend([bh[0], bh[1], flaeche.textur.mip_level_count() as f32 - 1.0, st.bildlicht]);
        w.extend([st.dunst, a.korn, if self.srgb { 1.0 } else { 0.0 }, a.belichtung]);
        let fokus = sub(m, a.auge);
        w.extend([dot(fokus, fokus).sqrt(), a.unschaerfe, a.gluehen, a.vignette]);
        w.extend([a.leben, st.wind, anteil_licht, st.spiegelung]);
        w.extend([st.helligkeit, if a.rohpixel { 1.0 } else { 0.0 }, st.qualitaet as u32 as f32, h.dunkel]);
        let v = |w: &mut Vec<f32>, c: V3, x: f32| w.extend([c[0], c[1], c[2], x]);
        v(&mut w, h.zenit, 0.0);
        v(&mut w, h.horizont, 0.0);
        v(&mut w, h.glut, st.wolken);
        v(&mut w, h.dunst, st.nebel);
        v(&mut w, h.fensterlicht, st.regen);
        v(&mut w, h.licht_richtung, 0.0);
        v(&mut w, h.licht_farbe, st.naesse);
        v(&mut w, h.sonne_richtung, h.sonne_scheibe);
        v(&mut w, h.mond_richtung, h.mond_scheibe);
        w.extend([h.sterne, h.laternen, 0.0, 0.0]);
        let kerze = if st.kerze { 1.0 + a.leben * (0.07 * (t * 5.7).sin() * (t * 1.9).sin() + 0.05 * (t * 9.1 + 0.6).sin() * (t * 3.1).cos()) } else { 0.0 };
        v(&mut w, zimmer::KERZE, kerze);
        v(&mut w, zimmer::tasse(self.bildformat, self.konsole), a.leben);
        for f in draussen::laternen() {
            v(&mut w, add(f, [0.0, draussen::LATERNE_LICHT, 0.0]), 0.0);
        }
        debug_assert_eq!(w.len() * 4, WELT_BYTES);
        let bytes: Vec<u8> = w.iter().flat_map(|f| f.to_le_bytes()).collect();
        queue.write_buffer(&self.uniform, 0, &bytes);
    }
}

impl Drop for Raum {
    fn drop(&mut self) {
        // Der Faden hält nur eigene Daten; er darf zu Ende rechnen, ohne dass jemand wartet.
        self.faden.lock().expect("Faden").take();
    }
}

fn felder_anlegen(device: &wgpu::Device, queue: &wgpu::Queue, ebenen: Vec<(Stufen, Stufen)>) -> Texturfelder {
    let (farben, eig): (Vec<_>, Vec<_>) = ebenen.into_iter().unzip();
    let (farben_textur, farben) = texturfeld(device, queue, &farben, wgpu::TextureFormat::Rgba8UnormSrgb);
    let (_, eigenschaften) = texturfeld(device, queue, &eig, wgpu::TextureFormat::Rgba8Unorm);
    Texturfelder { farben_textur, farben, eigenschaften }
}

/// Schneidet ein Bild mittig quadratisch zu und bringt es per Flächenmittel auf `g`×`g`.
fn quadrat(rgba: &[u8], breite: u32, hoehe: u32, g: u32) -> Vec<u8> {
    let seite = breite.min(hoehe).max(1);
    let (x0, y0) = ((breite - seite) / 2, (hoehe - seite) / 2);
    let mut daten = Vec::with_capacity((g * g * 4) as usize);
    for y in 0..g {
        for x in 0..g {
            let (ax, ex) = (x0 + x * seite / g, x0 + ((x + 1) * seite / g).max(x * seite / g + 1));
            let (ay, ey) = (y0 + y * seite / g, y0 + ((y + 1) * seite / g).max(y * seite / g + 1));
            let mut summe = [0.0f32; 3];
            let mut zahl = 0.0f32;
            for sy in ay..ey.min(hoehe) {
                for sx in ax..ex.min(breite) {
                    let i = ((sy * breite + sx) * 4) as usize;
                    for (s, w) in summe.iter_mut().zip(&rgba[i..i + 3]) {
                        *s += zu_linear(*w);
                    }
                    zahl += 1.0;
                }
            }
            daten.extend(summe.map(|s| zu_srgb(s / zahl.max(1.0))));
            daten.push(255);
        }
    }
    daten
}

fn tiefenziel(view: &wgpu::TextureView, store: wgpu::StoreOp) -> wgpu::RenderPassDepthStencilAttachment<'_> {
    wgpu::RenderPassDepthStencilAttachment { view, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store }), stencil_ops: None }
}

/// Ein Pass über das ganze Ziel; `dazu` legt das Ergebnis auf das Vorhandene.
fn voll(encoder: &mut wgpu::CommandEncoder, ziel: &wgpu::TextureView, p: &wgpu::RenderPipeline, g: &wgpu::BindGroup, dazu: bool) {
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("roehre-raum: Bildpass"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: ziel,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations { load: if dazu { wgpu::LoadOp::Load } else { wgpu::LoadOp::Clear(wgpu::Color::BLACK) }, store: wgpu::StoreOp::Store },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    pass.set_pipeline(p);
    pass.set_bind_group(0, g, &[]);
    pass.draw(0..3, 0..1);
}

fn pipelines(device: &wgpu::Device, quelltexte: &[String; 3], format: wgpu::TextureFormat) -> (Layouts, Pipelines) {
    let modul = |i: usize, name| device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some(name), source: wgpu::ShaderSource::Wgsl(quelltexte[i].as_str().into()) });
    let zimmer = modul(0, "roehre-raum: Zimmer");
    let aussen = modul(1, "roehre-raum: draußen");
    let nach = modul(2, "roehre-raum: Nachbearbeitung");
    let f = wgpu::ShaderStages::FRAGMENT;
    let vf = wgpu::ShaderStages::VERTEX_FRAGMENT;
    let glatt = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);
    let vergl = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison);
    let karte = wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Depth, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false };
    let bild = textur(wgpu::TextureViewDimension::D2, true);
    let feld = textur(wgpu::TextureViewDimension::D2Array, true);
    let layout = |e: &[wgpu::BindGroupLayoutEntry]| device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("roehre-raum"), entries: e });
    let l = Layouts {
        welt: layout(&[eintrag(0, UNIFORM, vf)]),
        aussen: layout(&[eintrag(0, UNIFORM, vf), eintrag(1, feld, f), eintrag(2, feld, f), eintrag(3, glatt, f), eintrag(4, karte, f), eintrag(5, vergl, f)]),
        mip_aussen: layout(&[eintrag(6, bild, f), eintrag(7, glatt, f)]),
        zimmer: layout(&[
            eintrag(0, UNIFORM, vf),
            eintrag(1, UNIFORM, f),
            eintrag(2, feld, f),
            eintrag(3, feld, f),
            eintrag(4, glatt, f),
            eintrag(5, bild, vf),
            eintrag(6, glatt, vf),
            eintrag(7, karte, f),
            eintrag(8, vergl, vf),
            eintrag(9, karte, f),
            eintrag(10, karte, vf),
            eintrag(11, bild, f),
        ]),
        dunst: layout(&[eintrag(0, UNIFORM, f), eintrag(1, bild, f), eintrag(2, glatt, f), eintrag(6, karte, f), eintrag(7, vergl, f), eintrag(8, karte, f), eintrag(9, bild, f)]),
        hell: layout(&[eintrag(1, bild, f)]),
        mip: layout(&[eintrag(1, bild, f), eintrag(2, glatt, f)]),
        nach: layout(&[eintrag(0, UNIFORM, f), eintrag(1, bild, f), eintrag(2, glatt, f), eintrag(3, bild, f), eintrag(4, bild, f), eintrag(5, bild, f)]),
    };
    let innen_ecken = [
        Some(wgpu::VertexBufferLayout { array_stride: 40, step_mode: wgpu::VertexStepMode::Vertex, attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Uint32, 4 => Float32] }),
        Some(wgpu::VertexBufferLayout { array_stride: 24, step_mode: wgpu::VertexStepMode::Vertex, attributes: &wgpu::vertex_attr_array![5 => Float16x4, 6 => Float16x4, 7 => Float16x4] }),
    ];
    let park_ecken = [
        Some(wgpu::VertexBufferLayout { array_stride: 32, step_mode: wgpu::VertexStepMode::Vertex, attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Snorm8x4, 2 => Float16x2, 3 => Unorm8x4, 4 => Float16x4] }),
        Some(wgpu::VertexBufferLayout { array_stride: 4, step_mode: wgpu::VertexStepMode::Vertex, attributes: &wgpu::vertex_attr_array![5 => Float16x2] }),
    ];
    let additiv = wgpu::BlendState {
        color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add },
        alpha: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::Zero, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add },
    };
    /// Tiefe: ohne | lesen und schreiben | dasselbe, auch bei gleicher Tiefe | nur lesen | Schattenkarte
    #[derive(Clone, Copy, PartialEq)]
    enum T {
        Ohne,
        Voll,
        Gleich,
        Lesen,
        Karte,
    }
    let bau = |name: &str, m: &wgpu::ShaderModule, layout: &wgpu::BindGroupLayout, ecke: &str, farbe: Option<&str>, puffer: &[Option<wgpu::VertexBufferLayout>], ziele: &[Option<wgpu::ColorTargetState>], tiefe: T, proben: u32| {
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some(name), bind_group_layouts: &[Some(layout)], immediate_size: 0 });
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(name),
            layout: Some(&pl),
            vertex: wgpu::VertexState { module: m, entry_point: Some(ecke), compilation_options: Default::default(), buffers: puffer },
            fragment: farbe.map(|e| wgpu::FragmentState { module: m, entry_point: Some(e), compilation_options: Default::default(), targets: ziele }),
            primitive: Default::default(),
            depth_stencil: (tiefe != T::Ohne).then(|| wgpu::DepthStencilState {
                format: TIEFE,
                depth_write_enabled: Some(tiefe != T::Lesen),
                depth_compare: Some(if matches!(tiefe, T::Lesen | T::Gleich) { wgpu::CompareFunction::LessEqual } else { wgpu::CompareFunction::Less }),
                stencil: Default::default(),
                bias: if tiefe == T::Karte { wgpu::DepthBiasState { constant: 2, slope_scale: 2.0, clamp: 0.0 } } else { Default::default() },
            }),
            multisample: wgpu::MultisampleState { count: proben, ..Default::default() },
            multiview_mask: None,
            cache: None,
        })
    };
    let hdr: [Option<wgpu::ColorTargetState>; 1] = [Some(HDR.into())];
    let hdr_dazu = [Some(wgpu::ColorTargetState { format: HDR, blend: Some(additiv), write_mask: wgpu::ColorWrites::ALL })];
    let zimmer_ziele = [Some(HDR.into()), Some(MASKE.into())];
    let teil_ziele = [Some(wgpu::ColorTargetState { format: HDR, blend: Some(additiv), write_mask: wgpu::ColorWrites::ALL }), Some(wgpu::ColorTargetState { format: MASKE, blend: None, write_mask: wgpu::ColorWrites::empty() })];
    let aus: [Option<wgpu::ColorTargetState>; 1] = [Some(format.into())];
    // Jede Pipeline auf einem eigenen Faden: der alte Direct3D-Übersetzer FXC braucht für das
    // Zimmer allein über eine Sekunde, nacheinander wären es zwei
    let p = std::thread::scope(|s| {
        let lampe_schatten = s.spawn(|| bau("Raum: Lampenschatten", &zimmer, &l.welt, "lampe_schatten", None, &innen_ecken, &[], T::Karte, 1));
        let vorlauf = s.spawn(|| bau("Raum: Vorlauf", &zimmer, &l.welt, "vor_ecke", None, &innen_ecken, &[], T::Voll, PROBEN));
        let bild_schatten = s.spawn(|| bau("Raum: Bildschatten", &zimmer, &l.welt, "bild_schatten_ecke", None, &innen_ecken, &[], T::Karte, 1));
        let sonne_schatten = s.spawn(|| bau("Raum: Sonnenschatten", &zimmer, &l.welt, "sonne_schatten", None, &innen_ecken, &[], T::Karte, 1));
        let park_sonnenschatten = s.spawn(|| bau("Raum: Baumschatten im Zimmer", &aussen, &l.welt, "park_sonnenschatten", None, &park_ecken, &[], T::Karte, 1));
        let park_parkschatten = s.spawn(|| bau("Raum: Baumschatten im Park", &aussen, &l.welt, "park_parkschatten", None, &park_ecken, &[], T::Karte, 1));
        let himmel = s.spawn(|| bau("Raum: Himmel", &aussen, &l.aussen, "himmel_ecke", Some("himmel_farbe"), &[], &hdr, T::Lesen, PROBEN));
        let park = s.spawn(|| bau("Raum: Park", &aussen, &l.aussen, "park_ecke", Some("park_farbe"), &park_ecken, &hdr, T::Voll, PROBEN));
        let fall = s.spawn(|| bau("Raum: fallendes Laub", &aussen, &l.aussen, "fall_ecke", Some("fall_farbe"), &[], &hdr, T::Voll, PROBEN));
        let regen = s.spawn(|| bau("Raum: Regen", &aussen, &l.aussen, "regen_ecke", Some("regen_farbe"), &[], &hdr_dazu, T::Lesen, PROBEN));
        let spiegelkerze = s.spawn(|| bau("Raum: Kerze in der Scheibe", &aussen, &l.aussen, "spiegelkerze_ecke", Some("spiegelkerze_farbe"), &[], &hdr_dazu, T::Lesen, PROBEN));
        let mip = s.spawn(|| bau("Raum: Außenstufen", &aussen, &l.mip_aussen, "voll_ecke", Some("mip_farbe"), &[], &hdr, T::Ohne, 1));
        let zimmer_bau = s.spawn(|| bau("Raum: Zimmer", &zimmer, &l.zimmer, "zimmer_ecke", Some("zimmer_farbe"), &innen_ecken, &zimmer_ziele, T::Gleich, PROBEN));
        let teilchen = s.spawn(|| bau("Raum: Teilchen", &zimmer, &l.zimmer, "teil_ecke", Some("teil_farbe"), &[], &teil_ziele, T::Lesen, PROBEN));
        let dunst = s.spawn(|| bau("Raum: Dunst", &nach, &l.dunst, "voll_ecke", Some("dunst_farbe"), &[], &hdr, T::Ohne, 1));
        let hell = s.spawn(|| bau("Raum: helle Anteile", &nach, &l.hell, "voll_ecke", Some("hell_farbe"), &[], &hdr, T::Ohne, 1));
        let ab = s.spawn(|| bau("Raum: Glühen ab", &nach, &l.mip, "voll_ecke", Some("mip_ab"), &[], &hdr, T::Ohne, 1));
        let auf = s.spawn(|| bau("Raum: Glühen auf", &nach, &l.mip, "voll_ecke", Some("mip_auf"), &[], &hdr_dazu, T::Ohne, 1));
        let nach = s.spawn(|| bau("Raum: Nachbearbeitung", &nach, &l.nach, "voll_ecke", Some("nach_farbe"), &[], &aus, T::Ohne, 1));
        let fertig = |f: std::thread::ScopedJoinHandle<'_, wgpu::RenderPipeline>| f.join().expect("Pipeline");
        Pipelines {
            lampe_schatten: fertig(lampe_schatten),
            vorlauf: fertig(vorlauf),
            bild_schatten: fertig(bild_schatten),
            sonne_schatten: fertig(sonne_schatten),
            park_sonnenschatten: fertig(park_sonnenschatten),
            park_parkschatten: fertig(park_parkschatten),
            himmel: fertig(himmel),
            park: fertig(park),
            fall: fertig(fall),
            regen: fertig(regen),
            spiegelkerze: fertig(spiegelkerze),
            mip: fertig(mip),
            zimmer: fertig(zimmer_bau),
            teilchen: fertig(teilchen),
            dunst: fertig(dunst),
            hell: fertig(hell),
            ab: fertig(ab),
            auf: fertig(auf),
            nach: fertig(nach),
        }
    });
    (l, p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn halbe_genauigkeit_trifft() {
        for x in [0.0f32, 1.0, -2.5, 0.001, 123.4, 0.33333] {
            let h = halb(x);
            let (vz, e, m) = ((h >> 15) as i32, ((h >> 10) & 31) as i32, (h & 0x3ff) as f32);
            let y = if e == 0 { 0.0 } else { (1.0 + m / 1024.0) * 2f32.powi(e - 15) } * if vz == 1 { -1.0 } else { 1.0 };
            assert!((x - y).abs() <= x.abs() * 0.002, "{x} {y}");
        }
    }

    /// Der Tiefenvorlauf im Shader lässt genau die Materialien aus, die ausgeschnitten sind. Käme
    /// eines dazu, stünde im Bild ein Loch, wo die durchsichtigen Teile liegen.
    #[test]
    fn vorlauf_kennt_alle_ausgeschnittenen_materialien() {
        let im_zimmer: std::collections::BTreeSet<u32> = zimmer::bauen(4.0 / 3.0, szene::Konsole::Keine).ecken.iter().map(|e| e.material).collect();
        let felder = texturen::erzeugen_fuer(&texturen::ALLE, 64);
        let loecher: Vec<u32> = (0..felder.len() as u32).filter(|i| im_zimmer.contains(i) && felder[*i as usize].0.chunks(4).any(|p| p[3] < 128)).collect();
        use texturen::Material::*;
        assert_eq!(loecher, [Blatt as u32, Buecher as u32, Beschriftung as u32, Skala as u32, Kanalskala as u32]);
    }

    #[test]
    fn sonnenkarte_trifft_das_fenster() {
        let r = norm([-0.3, 0.3, 0.9]);
        let m = licht_sicht(r, [-1.0, 1.5, 1.05], 1.0, 20.0, 6.0);
        let p = |q: V3| [0usize, 1, 2].map(|k| m[0][k] * q[0] + m[1][k] * q[1] + m[2][k] * q[2] + m[3][k]);
        let c = p([-1.0, 1.5, 1.05]);
        assert!(c[0].abs() < 1e-5 && c[1].abs() < 1e-5 && (c[2] - 20.0 / 26.0).abs() < 1e-5);
        // näher an der Sonne = kleinere Tiefe
        assert!(p(add([-1.0, 1.5, 1.05], r))[2] < c[2]);
    }

    /// Umfang der Szene und Rechenzeiten (Ausgabe mit --nocapture).
    #[test]
    fn umfang() {
        let t = std::time::Instant::now();
        let z = zimmer::bauen(szene::FORMAT_4_3, szene::Konsole::Keine);
        eprintln!("Zimmer: {} Ecken, {} Dreiecke, {:?}", z.ecken.len(), z.indizes.len() / 3, t.elapsed());
        assert!(z.indizes.len() / 3 < 600_000);
        let t = std::time::Instant::now();
        let a = draussen::bauen();
        eprintln!("Draußen: {} Ecken, {} Dreiecke, {:?}", a.ecken.len(), a.indizes.len() / 3, t.elapsed());
        assert!(a.indizes.len() / 3 < 600_000);
        assert!(z.indizes.iter().all(|&i| (i as usize) < z.ecken.len()) && a.indizes.iter().all(|&i| (i as usize) < a.ecken.len()));
        assert!(a.ecken.iter().all(|e| e.lage.iter().all(|x| x.is_finite()) && e.material < 256));
    }
}

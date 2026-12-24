//! Der gemeinsame Kern aller C-Wege: ein wgpu-Gerät mit Röhre und (bei Bedarf) 3D-Raum.

use std::path::PathBuf;

use roehre_raum::{Ansicht, Konsole, Raum, Szenenart};
use roehre_wgpu::{Ausgabe, Eingang, Einstellungen, FlaechenZiel, Roehre, Takt};

/// Was gezeichnet wird.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Modus {
    /// Das Bild der Röhre bildschirmfüllend (mit Gehäuse, falls eingestellt).
    Flach = 0,
    /// Der 3D-Vorführraum mit dem Fernseher (Optionen der Gruppe `raum`).
    Raum = 1,
}

impl Modus {
    pub(crate) fn aus(wert: i32) -> Result<Self, String> {
        match wert {
            0 => Ok(Modus::Flach),
            1 => Ok(Modus::Raum),
            _ => Err(format!("unbekannter Modus {wert} (0 = flach, 1 = Raum)")),
        }
    }
}

/// Höhe der Bildschirmfläche im 3D-Raum (das Röhrenbild als Material); die Breite folgt dem
/// Seitenverhältnis des Bildes (4:3: 1440).
const FLAECHE_HOEHE: u32 = 1080;

/// Seitenverhältnis des Bildes auf der Röhre (Breite/Höhe), wie es `bildformat.seitenverhaeltnis`
/// festlegt: danach wird im Raum der Fernseher gebaut (8:7, 4:3, 16:9 oder dazwischen).
fn bildformat(e: &Einstellungen, eingang: &Eingang, ziel: (u32, u32)) -> f32 {
    let f = match e.auswahl("bildformat.seitenverhaeltnis") {
        "pixelgenau" => eingang.breite as f64 * eingang.pixel_seitenverhaeltnis / eingang.hoehe.max(1) as f64,
        "16:9" => 16.0 / 9.0,
        "fenster" => ziel.0 as f64 / ziel.1.max(1) as f64,
        _ => 4.0 / 3.0,
    };
    (f as f32).clamp(1.0, 2.4)
}

/// Was einen neuen Raum nötig macht: Bildformat (der Fernseher wird breiter), Konsole, Szene.
#[derive(Clone, Copy, PartialEq)]
struct Bauplan {
    format: f32,
    konsole: Konsole,
    szene: Szenenart,
}

impl Bauplan {
    fn passt(&self, r: &Raum) -> bool {
        (r.bildformat() - self.format).abs() <= 0.004 && r.konsole() == self.konsole && r.szene() == self.szene
    }

    fn bauen(self, device: &wgpu::Device, queue: &wgpu::Queue, shader: &std::path::Path, ziel: wgpu::TextureFormat) -> Result<(Raum, FlaechenZiel), String> {
        let raum = Raum::neu_szene(device, queue, shader, ziel, self.format, self.konsole, self.szene).map_err(|f| f.to_string())?;
        let breite = ((FLAECHE_HOEHE as f32 * self.format / 2.0).round() as u32 * 2).max(2);
        Ok((raum, FlaechenZiel::neu(device, breite, FLAECHE_HOEHE)))
    }
}

type Baustelle = std::thread::JoinHandle<Result<(Raum, FlaechenZiel), String>>;

pub(crate) struct Arbeitsplatz {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    roehre: Roehre,
    raum: Option<(Raum, FlaechenZiel)>,
    /// Der nächste Raum entsteht nebenher; bis er steht, zeichnet der alte weiter
    baustelle: Option<Baustelle>,
    /// Auch der erste Raum entsteht nebenher; bis er steht, erscheint das flache Röhrenbild.
    /// Im Spiel ja (sonst steht es beim Einschalten 0,5 s), in der Launcher-Vorschau nein
    /// (dort zählt das eine bestellte Bild).
    nebenher: bool,
    format: wgpu::TextureFormat,
    shader: PathBuf,
    einstellungen: Einstellungen,
}

impl Arbeitsplatz {
    pub fn neu(device: wgpu::Device, queue: wgpu::Queue, shader: PathBuf, ausgabe: Ausgabe, e: Einstellungen, nebenher: bool) -> Result<Self, String> {
        let format = ausgabe.format;
        let roehre = Roehre::neu(&device, &queue, shader.clone(), e.clone(), ausgabe).map_err(|f| f.to_string())?;
        Ok(Self { device, queue, roehre, raum: None, baustelle: None, nebenher, format, shader, einstellungen: e })
    }

    /// Neue Einstellungen. Muss die Shaderkette gewechselt werden, geschieht das im
    /// Hintergrund; bis dahin zeichnet die alte weiter (mit `warten` wird gewartet).
    pub fn einstellungen(&mut self, e: &Einstellungen, warten: bool) -> Result<(), String> {
        if *e != self.einstellungen {
            self.einstellungen = e.clone();
            self.roehre.uebernehme(e.clone());
        }
        if warten {
            self.roehre.warte_auf_kette().map_err(|f| f.to_string())?;
        }
        Ok(())
    }

    /// Wartet auf einen Raum, der gerade nebenher entsteht.
    pub fn raum_abwarten(&mut self) -> Result<(), String> {
        if let Some(b) = self.baustelle.take() {
            self.raum = Some(b.join().map_err(|_| "Bau des Raums abgebrochen".to_string())??);
        }
        Ok(())
    }

    /// Zeichnet ein Bild in `ziel`.
    #[allow(clippy::too_many_arguments)]
    pub fn zeichne(
        &mut self,
        enc: &mut wgpu::CommandEncoder,
        eingang_textur: &wgpu::Texture,
        eingang: &Eingang,
        ziel: &wgpu::TextureView,
        groesse: (u32, u32),
        modus: Modus,
        zeit: f32,
        takt: Takt,
    ) -> Result<(), String> {
        match modus {
            Modus::Flach => self.roehre.zeichne_im_takt(enc, eingang_textur, eingang, ziel, groesse, takt).map(|_| ()).map_err(|f| f.to_string()),
            Modus::Raum => {
                // Der Fernseher hat das Format des Bildes. Ändert es sich (oder Konsole oder Szene),
                // wird ein neuer Raum gebaut, im Spiel immer nebenher, damit es beim Einschalten
                // und Umstellen nicht stockt (ein Raum braucht 0,5 s).
                let plan = Bauplan {
                    format: bildformat(&self.einstellungen, eingang, groesse),
                    konsole: Konsole::aus(self.einstellungen.auswahl("raum.konsole")),
                    szene: Szenenart::aus(self.einstellungen.auswahl("raum.szene")),
                };
                if self.raum.is_none() && !self.nebenher {
                    self.raum = Some(plan.bauen(&self.device, &self.queue, &self.shader, self.format)?);
                } else if self.baustelle.as_ref().is_some_and(|b| b.is_finished()) {
                    self.raum_abwarten()?;
                }
                if self.baustelle.is_none() && self.raum.as_ref().is_none_or(|(r, _)| !plan.passt(r)) {
                    let (device, queue, shader, ziel) = (self.device.clone(), self.queue.clone(), self.shader.clone(), self.format);
                    self.baustelle = std::thread::Builder::new().name("roehre: Raum".into()).spawn(move || plan.bauen(&device, &queue, &shader, ziel)).ok();
                }
                let Some((raum, flaeche)) = self.raum.as_mut() else {
                    return self.roehre.zeichne_im_takt(enc, eingang_textur, eingang, ziel, groesse, takt).map(|_| ()).map_err(|f| f.to_string());
                };
                let werte = self.roehre.zeichne_flaeche(enc, eingang_textur, eingang, flaeche).map_err(|f| f.to_string())?;
                let a = Ansicht::aus_einstellungen_fuer(&self.einstellungen, zeit, groesse.0 as f32 / groesse.1.max(1) as f32, raum.bildformat());
                raum.zeichne(&self.device, &self.queue, enc, ziel, groesse, flaeche, &werte, &a);
                Ok(())
            }
        }
    }
}

impl Drop for Arbeitsplatz {
    fn drop(&mut self) {
        // Das Gerät darf erst weg, wenn niemand mehr darauf baut
        if let Some(b) = self.baustelle.take() {
            let _ = b.join();
        }
    }
}

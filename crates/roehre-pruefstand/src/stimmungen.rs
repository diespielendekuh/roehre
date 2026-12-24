//! Fotos der Raumszene `herbst`: dieselbe Kamera zu allen Tageszeiten und Wettern, dazu Blicke
//! auf Fenster, Tisch und Lampe. Mit `-s` lassen sich beliebige Optionen dazusetzen
//! (`-s raum.wind=1,raum.kerze=false`), mit `--nur` einzelne Fotos wählen.

use std::path::Path;
use std::time::Instant;

use roehre_raum::{Ansicht, Raum, Szenenart};
use roehre_wgpu::{Einstellungen, Roehre, Wert};

use crate::gpu::{Gpu, ZIELFORMAT};
use crate::{eingang_von, lade_bild, lade_einstellungen, shader_ordner, Ergebnis};

/// (Name, Optionen, Zeit in s, Auge und Ziel oder leer = Kamera aus den Optionen)
type Foto = (&'static str, &'static str, f32, Option<([f32; 3], [f32; 3], f32)>);

const FOTOS: &[Foto] = &[
    ("nachmittag", "raum.tageszeit=nachmittag,raum.wetter=klar,raum.naehe=0.5", 4.0, None),
    ("abendrot", "raum.tageszeit=abendrot,raum.wetter=klar,raum.naehe=0.5", 4.0, None),
    ("daemmerung", "raum.tageszeit=daemmerung,raum.wetter=klar,raum.naehe=0.5", 4.0, None),
    ("nacht", "raum.tageszeit=nacht,raum.wetter=klar,raum.naehe=0.5", 4.0, None),
    ("morgen", "raum.tageszeit=morgen,raum.wetter=nebel,raum.naehe=0.5", 4.0, None),
    ("regen", "raum.tageszeit=daemmerung,raum.wetter=regen,raum.naehe=0.5", 40.0, None),
    ("nebel", "raum.tageszeit=nacht,raum.wetter=nebel,raum.naehe=0.5", 4.0, None),
    ("nah", "raum.tageszeit=daemmerung,raum.wetter=klar", 4.0, None),
    ("ganznah", "raum.tageszeit=daemmerung,raum.wetter=klar,raum.naehe=1", 4.0, None),
    ("weit", "raum.tageszeit=abendrot,raum.wetter=klar,raum.naehe=0", 4.0, None),
    ("weit-nacht", "raum.tageszeit=nacht,raum.wetter=klar,raum.naehe=0", 4.0, None),
    ("fenster-tag", "raum.tageszeit=nachmittag,raum.wetter=klar", 4.0, Some(([-0.75, 1.40, -0.90], [-1.32, 1.50, 1.05], 44.0))),
    ("fenster-abend", "raum.tageszeit=abendrot,raum.wetter=klar", 4.0, Some(([-0.75, 1.40, -0.90], [-1.32, 1.50, 1.05], 44.0))),
    ("fenster-daemmerung", "raum.tageszeit=daemmerung,raum.wetter=klar", 4.0, Some(([-0.75, 1.40, -0.90], [-1.32, 1.50, 1.05], 44.0))),
    ("fenster-nacht", "raum.tageszeit=nacht,raum.wetter=klar", 4.0, Some(([-0.75, 1.40, -0.90], [-1.32, 1.50, 1.05], 44.0))),
    ("fenster-regen", "raum.tageszeit=daemmerung,raum.wetter=regen", 40.0, Some(([-0.75, 1.40, -0.90], [-1.32, 1.50, 1.05], 44.0))),
    ("kerze", "raum.tageszeit=daemmerung,raum.wetter=regen", 40.0, Some(([-0.45, 1.12, 0.10], [-0.92, 1.02, 1.05], 40.0))),
    ("tisch", "raum.tageszeit=abendrot,raum.wetter=klar", 4.0, Some(([0.55, 1.15, -0.95], [0.10, 0.76, -0.20], 38.0))),
    ("lampe", "raum.tageszeit=nacht,raum.wetter=klar", 4.0, Some(([0.40, 1.30, -1.40], [1.40, 1.15, 0.80], 44.0))),
    ("boden", "raum.tageszeit=abendrot,raum.wetter=klar", 4.0, Some(([-0.40, 1.60, -2.60], [-0.50, 0.30, 0.20], 50.0))),
];

/// Setzt `schluessel=wert,…` (Zahl, true/false oder Name einer Auswahl).
pub fn setze(e: &mut Einstellungen, liste: &str) -> Ergebnis {
    for teil in liste.split(',').filter(|t| !t.trim().is_empty()) {
        let (k, w) = teil.split_once('=').ok_or_else(|| format!("„{teil}“ ist kein schluessel=wert"))?;
        let (k, w) = (k.trim(), w.trim());
        let wert = match (w.parse::<f64>(), w.parse::<bool>()) {
            (Ok(z), _) => Wert::Zahl(z),
            (_, Ok(s)) => Wert::Schalter(s),
            _ => Wert::Auswahl(w.into()),
        };
        for h in e.setze(k, wert) {
            return Err(format!("{teil}: {h}").into());
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub fn fotografieren(v: &str, bild: &str, g: (u32, u32), ordner: &Path, dazu: &str, nur: &str, zeit: Option<f32>, sofort: bool, alle_stimmungen: bool) -> Ergebnis {
    std::fs::create_dir_all(ordner)?;
    let gpu = Gpu::neu();
    eprintln!("{}", gpu.adapter_name);
    let bild = lade_bild(bild)?;
    let eingang = gpu.eingang(&bild);
    let mut basis = lade_einstellungen(v)?;
    setze(&mut basis, dazu)?;
    let mut roehre = Roehre::neu(&gpu.device, &gpu.queue, shader_ordner(), basis.clone(), ZIELFORMAT)?;
    let flaeche = roehre_wgpu::FlaechenZiel::neu(&gpu.device, 1440, 1080);
    let t = Instant::now();
    let konsole = roehre_raum::Konsole::aus(basis.auswahl("raum.konsole"));
    let mut raum = Raum::neu_szene(&gpu.device, &gpu.queue, &shader_ordner(), ZIELFORMAT, 4.0 / 3.0, konsole, Szenenart::aus(basis.auswahl("raum.szene")))?;
    eprintln!("Raum aufgebaut: {} Dreiecke, {:.2} s", raum.dreiecke(), t.elapsed().as_secs_f64());
    if !sofort {
        raum.warte_auf_licht();
        eprintln!("Licht gerechnet nach {:.2} s", t.elapsed().as_secs_f64());
    }
    let mut werte = None;
    for _ in 0..3 {
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        werte = Some(roehre.zeichne_flaeche(&mut enc, &eingang, &eingang_von(&bild), &flaeche)?);
        gpu.queue.submit([enc.finish()]);
    }
    let werte = werte.expect("gezeichnet");
    if alle_stimmungen {
        for s in roehre_modell::raumstimmungen() {
            for (art, naehe) in [("", 0.5), ("-weit", 0.1)] {
                let mut e = basis.clone();
                s.anwenden(&mut e);
                e.setze("raum.naehe", roehre_modell::Wert::Zahl(naehe));
                e.setze("raum.schwenk", roehre_modell::Wert::Auswahl("aus".into()));
                setze(&mut e, dazu)?;
                let a = Ansicht::aus_einstellungen(&e, zeit.unwrap_or(300.0), g.0 as f32 / g.1 as f32);
                let ziel = gpu.ziel(g.0, g.1);
                let mut enc = gpu.device.create_command_encoder(&Default::default());
                raum.zeichne(&gpu.device, &gpu.queue, &mut enc, &ziel.create_view(&Default::default()), g, &flaeche, &werte, &a);
                gpu.queue.submit([enc.finish()]);
                gpu.lies(&ziel).save(ordner.join(format!("stimmung-{}{art}.png", s.schluessel)))?;
            }
        }
        return Ok(());
    }
    let auswahl: Vec<&str> = nur.split(',').filter(|s| !s.is_empty()).collect();
    for (name, optionen, z, lage) in FOTOS {
        if !auswahl.is_empty() && !auswahl.contains(name) {
            continue;
        }
        let mut e = basis.clone();
        setze(&mut e, optionen)?;
        setze(&mut e, dazu)?;
        let mut a = Ansicht::aus_einstellungen(&e, zeit.unwrap_or(*z), g.0 as f32 / g.1 as f32);
        if let Some((auge, ziel, winkel)) = lage {
            a.auge = *auge;
            a.ziel = *ziel;
            a.blickwinkel = *winkel;
            a.verschiebung = [0.0; 2];
        }
        let ziel = gpu.ziel(g.0, g.1);
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        raum.zeichne(&gpu.device, &gpu.queue, &mut enc, &ziel.create_view(&Default::default()), g, &flaeche, &werte, &a);
        gpu.queue.submit([enc.finish()]);
        gpu.lies(&ziel).save(ordner.join(format!("{name}.png")))?;
    }
    eprintln!("{} Fotos in {}", if auswahl.is_empty() { FOTOS.len() } else { auswahl.len() }, ordner.display());
    Ok(())
}

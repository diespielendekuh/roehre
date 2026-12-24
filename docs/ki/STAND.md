# Stand von roehre (für KIs und Menschen)

**Zuletzt aktualisiert:** 2026-12-24 (neue Raumszene `herbst` mit Fenster, Tageszeit und Wetter, fertige Raumstimmungen, Filterfehler behoben, Raum lädt ohne Aussetzer) · **Standardbranch:** `claude/exciting-brahmagupta-5fyjr0`

Diese Datei ist die eine Stelle, an der der aktuelle Stand steht. Wer roehre ändert,
aktualisiert sie (Regeln: [AGENTS.md](../../AGENTS.md)).

## 1. Was roehre ist

Eine Bibliothek, die das Bild eines Spiels wie auf einer echten Röhre darstellt: Signal (RGB,
S-Video, Composite, Antenne; NTSC/PAL), Strahl und Zeilen, Phosphormaske, Leuchtstoff,
Licht im Glas, Wölbung, Helligkeitsausgleich, HDR. Unterbau ist
[librashader](https://github.com/SnowflakePowered/librashader) 0.12.1, das RetroArch-„slang“-
Shaderketten ausführt; die Röhre selbst ist crt-guest-advanced (GPL-2.0+), ergänzt um eigene
Stufen davor und danach.

```
Spielbild → [Vorstufe: virtuelle Zeilen] → [Röhre: guest-advanced] → [Zusammensetzen: Lage, Hintergrund, SDR/HDR] → Ziel
            eigen (MIT/Apache)              fremd (GPL)                eigen (MIT/Apache)
```

## 2. Was fertig ist

| Bereich | Stand | Wo |
|---|---|---|
| Einstellungsmodell (88 Optionen, 13 Gruppen, Grenzen, deutsche Texte, TOML/JSON, Versionierung) | fertig | `crates/roehre-modell` |
| Voreinstellungen `aus`, `scart-rgb`, `wohnzimmer-90er-composite`, `wohnzimmer-90er-pal`, `svideo`, `pvm`, `bvm`, `arcade`, `pc-vga`, `breitbild-roehre` | fertig, auf Helligkeit und Moiré abgestimmt | `crates/roehre-modell/voreinstellungen/*.toml` |
| Breitbild-Röhre (16:9-Glas, 4:3-Inhalt) | fertig (`bildformat.roehrenformat`) | `gehaeuse.rs` |
| GPL-freie Variante (crt-beans, MIT): Option `allgemein.lizenz`, Voreinstellungen `mit-rgb` und `mit-composite`, automatischer Rückfall ohne GPL-Ordner, eigener Helligkeitspass | fertig, Prüflauf (Referenzen, Moiré, Helligkeit) bestanden; Grenzen siehe Abschnitt 5 | `roehre-kette` (`plane_beans`), `shader/eigen/beans/` |
| Prüflauf: Referenzbilder, Moiré-, Helligkeitsgrenzen | fertig; GitHub-Workflow noch nie gelaufen | `roehre-pruefstand pruefe`, `.github/workflows/pruefung.yml` |
| Rust-Schnittstelle für wgpu 30 | fertig | `crates/roehre-wgpu` |
| Seitenverhältnis, Pixel-Seitenverhältnis, ganzzahlige Skalierung, Füllung | fertig | `crates/roehre-wgpu/src/flaeche.rs` |
| Virtuelle Zeilenzahl für hochaufgelöste 3D-Bilder | fertig | `shader/eigen/virtuelle-zeilen.slang` |
| HDR (scRGB, HDR10) mit Helligkeitseichung | fertig, nur gemessen, nicht auf HDR-Bildschirm angesehen | `crates/roehre-wgpu/src/eichung.rs`, `zusammensetzen.wgsl` |
| Flächen-Modus (Röhrenbildschirm als Objekt in einer 3D-Szene) | fertig; HLSL-Fassung ungeprüft | `bildschirmflaeche.rs`, `shader/eigen/flaeche/` |
| Umschalten ohne Ruckeln (Kettenbau im Hintergrund) | fertig | `Roehre::uebernehme` |
| Gehäuse (nur Glas, Fernseher, Monitor, Automat), berechnet, mit Spiegelung und Licht des Bildes | fertig; nur wgpu (WGSL) | `gehaeuse.rs`, `zusammensetzen.wgsl` |
| Bewegungsschärfe für 120–480 Hz: Strahlsimulation (Blur Busters, mit echtem Vorgängerbild) und Schwarzbilder | fertig; am echten Bildschirm ungeprüft | `Roehre::zeichne_im_takt`, `zusammensetzen.wgsl` |
| Vorschau-Programm mit Fenster (Testbild/PNG/Folge, A/B-Vergleich, Lupe, Bildschirmfoto, alle Optionen) | fertig | `crates/roehre-vorschau` |
| Fernseher im 3D-Raum in jedem Bildformat (8:7 SNES pixelgenau, 4:3, 16:9, stufenlos 1:1 bis 2,4:1): Röhre und Mantel folgen dem Bild, Tisch und Gegenstände passen sich an; Helligkeit des Bildes einstellbar und ohne Überstrahlen | fertig (2026-11-10), Bilder `docs/bilder/formate/` | `szene::bauen_fuer`, `Raum::neu_fuer`, `raum3d.wgsl` (`bild_strahldichte`) |
| 3D-Vorführraum (Wohnzimmer der 80er, Röhrenfernseher nach Art früher 80er-Tischgeräte (Nussbaum, dunkle Aluminiumblende mit gerundetem Bildtunnel, Bediensäule mit VHF-/UHF-Wählern, Feinreglern und Lamellen) auf Eichentisch, Videorekorder, Kassetten, Park am Hang vor dem Fenster mit ziehenden Wolken und Auto (Option `raum.leben`), späte PS2-Optik, Rohpixel-Texturen 256², eigenes Wandbild, Tiefenunschärfe, Glühen nur aus Leuchtflächen) | fertig in Rust/wgpu; am echten Bildschirm und in der Leistung ungeprüft | `crates/roehre-raum`, `shader/eigen/raum/raum3d.wgsl` |
| **Raumszene `herbst`** (Standard seit 2026-12-24): dasselbe Zimmer in herbstlicher Stimmung, mit Fenster zum Park, Bäumen im Wind, fallendem Laub, Tageszeit vom Nachmittag bis zur Nacht, Wetter (klar, Nebel, Regen, wechselhaft), Kerze, Staub und Lichtstrahlen, vorberechnetem Raumlicht; 12 Optionen (`raum.szene`, `.tageszeit`, `.tagesdauer`, `.wetter`, `.wind`, `.bildlicht`, `.glasspiegelung`, `.helligkeit`, `.dunst`, `.kerze`, `.lampenfarbe`, `.qualitaet`). `klassisch` ist die Szene von vorher | fertig, Bilder `docs/bilder/herbst/`; Vulkan und D3D12 (FXC) stimmen überein; in einem Spiel noch nicht gesehen | `crates/roehre-raum/src/herbst/`, `tageslicht.rs`, `shader/eigen/raum/herbst_*.wgsl`, `roehre-pruefstand szene` |
| **Raumstimmungen**: sechs fertige Kombinationen (Herbsttag, Abendsonne, Regenabend, Nebelmorgen, Kerzenschein, nur der Fernseher) für eine einfache Auswahl im Menü | fertig, auch im Katalog-JSON (`raumstimmungen`) | `roehre-modell/src/raumstimmungen.rs` |
| Kamera des Raums (Nähe weit/mittel/nah/ganz nah, Blickwinkel, Schwenk, Lage im Fenster per Lens Shift, 4:3–32:9) als Optionen der Gruppe `raum` mit Festwerten (`festwerte()`) | fertig, mit Prüfläufen (nie abgeschnitten, Anteil, Schwenk hält das Gerät fest) | `Kamera`, `Ansicht::aus_einstellungen`, `roehre-pruefstand kamera` |
| C-API für C/C++-Spiele (`roehre.h`): Katalog als JSON, Einstellungen, Vorschaubild als RGBA (Launcher), Austausch mit Vulkan- und D3D12-Spielen über geteilten Grafikspeicher, flach und 3D-Raum, Strahlsimulation | fertig; **D3D12 auf RTX 5070 Ti geprüft** (flach und Raum, Testmuster korrekt); Vulkan unter Windows auf RTX 5070 Ti geprüft (Bilder korrekt; ob mit geteilten Semaphoren oder im Notweg, sagt die Ausgabe des Laufs – vom Anwender noch zu bestätigen), unter Linux auf lavapipe im Notweg | `crates/roehre-c`, `crates/roehre-c/LIESMICH.md` |
| Leistungsmessung (Filter / 3D-Raum, 1080p / 4K, Kosten je Regler) | gemessen auf RTX 5070 Ti (Vulkan), siehe Abschnitt 2a; D3D12 und schwächere Karten offen | `roehre-pruefstand leistung`, `docs/messungen/` |
| Versionsfreie Stufen für ältere wgpu-Fassungen (W-009): `scharf-bilinear` (mit Regler »weichheit«), `mmpx`, `lcd-raster`, `farbe`, `leuchten` mit Zusatzstufe `leuchten-hof` (Bindung 3), ScaleFX, OmniScale und die drei crt-beans-Ketten (von librashader erzeugt) als WGSL mit Pass-Beschreibung, ohne Abhängigkeiten; Ausführer als Vorbild im Prüfstand | `scharf-bilinear` gegen librashader ±1, `mmpx` GPU = CPU, crt-beans gegen librashader 0; nur auf **Branch `helfer/terranigma`** | `crates/roehre-wgsl`, `roehre-pruefstand wgsl`, `wgsl-erzeugen` |
| Englische Texte (alle Optionen, Auswahlwerte, Voreinstellungen) | fertig, mit Wache | `katalog.rs`, `voreinstellungen/*.toml` |

## 2a. Leistung (gemessen 2026-11-02, NVIDIA RTX 5070 Ti, Vulkan, GPU-Zeitstempel)

Spielbild 320×240, Millisekunden je Bild (Median), Budget bei 60 Hz 16,7 ms. Volle Tabelle:
`docs/messungen/2026-11-02_rtx5070ti_vulkan.md`.

| Fall | 1080p | 4K | Anteil am 60-Hz-Budget (4K) |
|---|---|---|---|
| Nur Filter, günstigste Röhre (`pc-vga`, `bvm`, `pvm`) | 0,15–0,16 | 0,48–0,56 | 3 % |
| Nur Filter, `scart-rgb` | 0,20 | 0,61 | 4 % |
| Nur Filter, teuerste (`wohnzimmer-90er-composite`, `svideo`) | 0,66 | 1,00 | 6 % |
| 3D-Raum (Standard, mit Unschärfe und Glühen) | 1,17 | 2,52 | 15 % |
| 3D-Raum ohne Unschärfe und Glühen | 1,10 | 2,01 | 12 % |

Kosten je Regler (4K, gegenüber `scart-rgb` 0,63 ms): Composite/S-Video +0,4 ms (NTSC-Pässe);
Leistungsstufe „leicht“ −0,18 ms; Maske, Licht im Glas, Gehäuse, Wölbung, HDR je unter 0,1 ms;
Strahlsimulation 0,23 ms je Bildschirmauffrischung (bei 240 Hz von 4,2 ms Budget).
Einordnung: Das Ziel „unter 2 ms bei 4K“ hält jede Voreinstellung auf dieser Karte mit Abstand;
der 3D-Raum liegt bei 4K knapp darüber. Eine Mittelklassekarte (etwa halb so schnell) ist nicht
gemessen; hochgerechnet läge die teuerste Röhre bei rund 2 ms und der Raum bei rund 5 ms.

**Raum neu gemessen am 2026-12-24** (samt Filter `wohnzimmer-90er-composite`, volle Tabelle:
`docs/messungen/2026-12-24_rtx5070ti_vulkan_raum.md`):

| Fall | 1080p | 4K | Anteil am 60-Hz-Budget (4K) |
|---|---|---|---|
| Herbst, Abendrot (Standard) | 1.91 (2.74) | 4.02 (4.83) | 24 % |
| Herbst, Nacht | 2.01 (2.14) | 4.12 (4.47) | 25 % |
| Herbst, Dämmerung und Regen | 2.00 (2.11) | 4.14 (4.95) | 25 % |
| Herbst, Abendrot, Nähe weit (mehr Raum im Bild) | 2.35 (2.60) | 4.87 (5.37) | 29 % |
| Herbst, Abendrot, Nähe ganz nah | 1.84 (1.95) | 3.70 (4.22) | 22 % |
| Herbst, Abendrot, Qualität sparsam | 1.59 (1.66) | 2.94 (3.64) | 18 % |
| Herbst, Abendrot, Qualität hoch | 2.17 (2.87) | 4.37 (5.20) | 26 % |
| Herbst, Abendrot, ohne Dunst, Unschärfe, Glühen | 1.86 (1.98) | 3.90 (4.61) | 23 % |
| Klassische Szene | 1.65 (1.65) | 4.18 (4.76) | 25 % |

Aufbau des Raums 0,5 s; danach rechnen Hintergrundfäden (nachrangig) etwa zwei Sekunden am
Raumlicht und an den feinen Texturen. Längstes Bild dabei 7 ms (Vulkan) und 10 ms (D3D12),
`roehre-pruefstand stocken`.

## 3. Einbauen (Rust, wgpu)

**Abhängigkeiten:** wgpu **30** (librashader 0.12 setzt das voraus; egui-wgpu 0.36/0.37 passt
dazu). Ein Spiel mit älterem wgpu muss anheben.

```toml
[dependencies]
roehre-wgpu = { git = "https://github.com/diespielendekuh/roehre", branch = "claude/exciting-brahmagupta-5fyjr0" }
```

```rust
use roehre_wgpu::{Roehre, Eingang, Einstellungen, Ausgabe};

// Gerät: roehre_wgpu::empfohlene_features() anfordern, soweit der Adapter sie hat.
let einstellungen = Einstellungen::voreinstellung("scart-rgb")?;     // oder aus TOML/JSON
let mut roehre = Roehre::neu(&device, &queue, "shader", einstellungen,
                             Ausgabe::sdr(surface_format))?;         // oder Ausgabe::scrgb() / hdr10()
let eingang = Eingang { breite: 256, hoehe: 224, pixel_seitenverhaeltnis: 8.0 / 7.0 };

// je Bild:
let rechteck = roehre.zeichne(&mut encoder, &spielbild_textur, &eingang, &ziel_ansicht, (breite, hoehe))?;
// Bildschirm mit mehr Hertz als das Spiel (z. B. 240 Hz, 60 Bilder/s), Bewegungsschärfe an:
// je Bildschirmauffrischung aufrufen, neues_spielbild nur bei der ersten nach einem neuen Bild
let takt = roehre_wgpu::Takt { neues_spielbild, teilbilder_je_spielbild: 240.0 / 60.0 };
roehre.zeichne_im_takt(&mut encoder, &spielbild_textur, &eingang, &ziel_ansicht, (breite, hoehe), takt)?;
// Einstellung geändert (z. B. aus dem Menü):
roehre.uebernehme(neue_einstellungen);    // Regler sofort, Kettenwechsel im Hintergrund
```

- `spielbild_textur`: das unvergrößerte Spielbild (`Rgba8Unorm`, sRGB-kodierte Werte, wie sie
  das Spiel erzeugt), Verwendung `TEXTURE_BINDING`.
- `zeichne` füllt das **ganze** Ziel (Röhrenfläche mittig, Rest Hintergrund `roehre.hintergrund`,
  linear; mit `gehaeuse.typ` zusätzlich Glas und Gehäuse). Ein Menü des Spiels wird danach
  darübergezeichnet. `roehre.anordnung(…)` liefert Bildfläche, Glas und Gehäuseform.
- Der Rückgabewert ist die Röhrenfläche in Pixeln (z. B. für Mauskoordinaten).
- **Shader-Ordner:** `shader/` aus diesem Repository wird **als Ordner neben dem Spiel**
  ausgeliefert (GPL-Shader werden bewusst nicht eingebettet). Pfad bei `Roehre::neu` angeben.

### Flächen-Modus (Bildschirm in einer 3D-Szene)

```rust
let ziel = roehre_wgpu::FlaechenZiel::neu(&device, 1440, 1080);
let werte = roehre.zeichne_flaeche(&mut encoder, &spielbild_textur, &eingang, &ziel)?;
// Im Material des Bildschirm-Modells: Farbe aus ziel.ansicht_srgb (trilinear, anisotrop),
// multipliziert mit roehre_maske(uv, werte) aus shader/eigen/flaeche/roehre_maske.wgsl
// (oder .glsl/.hlsl); werte.als_bytes() ist das Uniform-Struct.
```

Vorführung und Beispielcode: `crates/roehre-pruefstand/src/szene3d.rs`.

### Einstellungen im Menü des Spiels

roehre liefert **keine Oberfläche**. Das Spiel baut sein Menü aus dem Katalog:

```rust
for o in roehre_wgpu::modell::katalog() {
    // o.schluessel ("maske.typ"), o.gruppe.name().de, o.name.de, o.beschreibung.de,
    // o.art (Zahl{min,max,schritt,standard,einheit} | Ganzzahl | Schalter | Auswahl{werte}),
    // o.kosten, o.wirkt_wenn (nur anzeigen, wenn …)
}
let mut e = roehre.einstellungen().clone();
e.setze("maske.staerke", roehre_wgpu::Wert::Zahl(0.5));   // prüft Grenzen, liefert Hinweise
roehre.uebernehme(e);
let datei = roehre.einstellungen().als_toml(true);        // speichern (nur Abweichungen)
```

Voreinstellungen: `roehre_wgpu::modell::voreinstellungen()` (Schlüssel, Name, Beschreibung,
Lizenzmerkmal).

## 3a. Einbauen (C/C++, Vulkan oder D3D12)

`crates/roehre-c/include/roehre.h` und `crates/roehre-c/LIESMICH.md`. Kurz: roehre rechnet auf
einem eigenen Gerät derselben Grafikkarte; das Spiel kopiert sein Bild in ein geteiltes Bild
EINGANG, meldet „bereit“, ruft `roehre_austausch_zeichnen` auf, wartet auf „fertig“ und kopiert
ZIEL in seine Swapchain. D3D12 braucht am Gerät des Spiels keine Änderung, Vulkan zwei
Erweiterungen. Ist die Swapchain des Spiels BGRA8 (RT64/plume unter D3D12), `kanalfolge =
ROEHRE_KANALFOLGE_BGRA` setzen: dann genügen Kopien. **Ghost Return** (RT64, D3D12) zeigt den
Einbau ganz ohne Eingriff in RT64 über dessen Zeichen-Hook, mit einem Bild Verzögerung:
`docs/integration/ghost-return.md`. Für Mission: Impossible (RT64) steht die Einstiegsstelle in
`docs/integration/mission-impossible.md`.

## 4. Wichtige Optionen (Auszug)

| Schlüssel | Bedeutung |
|---|---|
| `allgemein.roehre` | Röhre an/aus (aus = nur sauber eingepasst) |
| `signal.art`, `signal.norm` | rgb/svideo/composite/antenne, ntsc/pal |
| `maske.typ`, `maske.staerke`, `maske.triaden` | Maskenart, Stärke, Tripel über die Breite |
| `geometrie.woelbung_x/_y`, `geometrie.ecken`, `geometrie.overscan` | Glas und Rand |
| `helligkeit.ausgleich_*`, `helligkeit.nachher` | Helligkeitsausgleich SDR |
| `helligkeit.hdr_weiss`, `helligkeit.hdr_spitze` | HDR in nit |
| `bildformat.seitenverhaeltnis`, `bildformat.ganzzahlig`, `bildformat.fuellung` | Einpassen |
| `eingang.zeilen`, `eingang.waagerecht` | virtuelle Zeilenzahl (0 = automatisch) |
| `gehaeuse.typ`, `gehaeuse.zoom`, `bildformat.roehrenformat` | Gehäuse, Nähe, 16:9-Glas |
| `bewegung.modus`, `bewegung.helligkeit` | Strahlsimulation/Schwarzbilder ab 120 Hz |

Vollständig: `crates/roehre-modell/src/katalog.rs`.

## 5. Bekannte Grenzen

- **GPL-freie Variante (crt-beans):** kein gewölbtes Glas, keine Bildecken und Vignette, keine
  Farbsäume oder Regenbogen bei Composite (nur weichere Farbe über die Bandbreite), keine
  Konvergenzfehler, kein Nachleuchten, nur Streifenmaske (2–5 Pixel je Tripel; die Stärke mischt
  seit 2026-12-24 der eigene Helligkeitspass), PAL wie NTSC. Der Strahl ist weicher als bei crt-beans selbst, sonst schweben die
  Zeilen bei 1080p (gemessen bis 3,25 %). Vergleich: `docs/bilder/gpl-frei/vergleich.jpg`
  (oben scart-rgb / mit-rgb, unten Composite GPL / MIT).

- Bekommt eine Zeile weniger als 4 Pixel (z. B. 720p), rastet die Bildhöhe automatisch auf ein
  ganzzahliges Vielfaches ein (Bild bis 30 % kleiner); sonst schweben die Zeilen.
- PVM, BVM, VGA skalieren ganzzahlig (harte Zeilen schweben sonst); bei 1080p ist das Bild
  dadurch 896 Pixel hoch.
- Composite: blaue Schrift auf Schwarz bleibt weich (wie am echten Gerät).
- Alles bisher nur auf der CPU (lavapipe) gerendert; Leistung auf echter GPU ungemessen.
- Nur Rust/wgpu. C/C++-Spiele (Vulkan, D3D12) brauchen das C-API (Wunsch W-001).

## 6. Änderungen an Schnittstellen

| Datum | Änderung |
|---|---|
| 2026-12-24 | **Der Raum sieht anders aus:** Standard von `raum.szene` ist `herbst`; die alte Szene heißt `klassisch`. Zwölf neue Optionen (Abschnitt 2). `raum.rohpixel` ist jetzt aus. Einstellungsversion **2**: Texte mit `version = 1` verlieren beim Laden `raum.rohpixel` (alter Standard); Texte **ohne** `version` werden nicht umgestellt, das Spiel muss ein altes `rohpixel = true` dann selbst verwerfen. |
| 2026-12-24 | Neu: `roehre_modell::raumstimmungen()`, im Katalog-JSON `raumstimmungen`. `Raum::neu_szene(…, Szenenart)`, `Raum::szene()`. Die C-API baut jeden Raum im Hintergrund: den ersten hinter dem flachen Bild, beim Wechsel von Konsole, Szene oder Bildformat zeichnet der alte weiter. `roehre_austausch_warten` wartet auch darauf. |
| 2026-12-24 | `roehre_kette::Kontext` hat das neue Feld `verdoppelt`. `leuchtstoff.profil` trifft jetzt die Matrix seines Namens (vorher um eins verschoben) und das Trinitron-Profil hat neutrales Weiß: Bilder mit Profil ändern sich leicht in der Farbe. `pc-vga` zeichnet ohne Platz für 480 Zeilen lückenlos. In der MIT-Kette wirken `maske.staerke` und `maske.staerke_dunkel` (vorher immer volle Streifen). |
| 2026-11-10 | Neue Option `raum.konsole` (`keine`, `n64`): Spielkonsole mit Controller auf dem Tisch, nur nach echten Vorbildern. Neu: `szene::Konsole`, `Raum::neu_mit(…, bildformat, konsole)`, `Raum::konsole()`. Fünf Materialien am Ende von `texturen::Material` ergänzt (Reihenfolge der bisherigen unverändert). |
| 2026-11-10 | Neue Option `raum.bildhelligkeit` (0,5 … 1,5, Standard 1,0): Das Bild auf dem Fernseher überstrahlt nicht mehr; bei 1,0 entspricht es dem flachen Modus (vorher lag mittleres Grau bei 0,85). Wer die alte, grelle Wirkung will, stellt höher. Neu: `Raum::neu_fuer(…, bildformat)`, `Raum::bildformat()`, `szene::bauen_fuer`, `Kamera::bildformat`, `Ansicht::aus_einstellungen_fuer`; die bisherigen Funktionen bauen weiter das 4:3-Gerät. Die C-API wählt das Format selbst aus dem Bild. |
| 2026-11-10 | `RoehreAustauschParameter` hat am Ende das neue Feld `kanalfolge` (0 RGBA, 1 BGRA; BGRA nur mit Ausgabe SDR). Ältere Aufrufer mit kleinerer `struktur_groesse` laufen unverändert. Der D3D12-Weg übersetzt Shader jetzt mit FXC statt mit einer im Prozess gefundenen `dxcompiler.dll` (überschreibbar mit `WGPU_DX12_COMPILER`). |
| 2026-11-02 | Etappe 7: neue Kiste `roehre-c` mit `include/roehre.h`. Etappe 6: Gruppe `raum` (10 Optionen), `roehre_modell::festwerte`, `roehre_raum::Kamera`, `Ansicht::aus_einstellungen`; `Ansicht::sitzplatz` bleibt als Kurzform. |
| 2026-11-02 | Etappe 5: `Roehre::zeichne_im_takt`, `Takt`; Optionen `bewegung.*`. |
| 2026-11-02 | Etappe 4: Optionen `gehaeuse.*`, `bildformat.roehrenformat`; `Roehre::anordnung`; automatisches Einrasten unter 4 px je Zeile (Bildgröße bei kleinen Fenstern etwas kleiner als vorher). |
| 2026-11-02 | Standard von `helligkeit.gamma_ausgang` 1,95 → 2,4 und von `maske.staerke_dunkel` 1,1 → 0,4 (Mitteltöne waren zu dunkel). Gespeicherte Einstellungen mit den alten Werten bleiben gültig. |
| 2026-11-02 | Neue Optionen `strahl.zeilenverdopplung`, `signal.bandbreite`. |
| 2026-11-02 | `Roehre::neu` nimmt `impl Into<Ausgabe>` statt `wgpu::TextureFormat` (ein Format allein heißt weiterhin SDR). |
| 2026-11-02 | `roehre_kette::Kontext` hat neue Felder `hdr`, `flaeche_modus`; `virtuelle_groesse` braucht die Zielhöhe. |

## 7. Wo was liegt

| Pfad | Inhalt |
|---|---|
| `crates/roehre-modell` | Optionen, Einstellungen, Voreinstellungen (ohne GPU) |
| `crates/roehre-kette` | Einstellungen → Shaderkette und Parameter (Zuordnung zu guest-advanced) |
| `crates/roehre-wgpu` | Rust-Schnittstelle, Zusammensetzen, HDR-Eichung, Flächen-Modus |
| `crates/roehre-testbilder` | selbst erzeugte Testbilder |
| `crates/roehre-pruefstand` | Fotos, Moiré-, HDR- und Umschaltmessung ohne Fenster |
| `shader/eigen` | eigene Shader |
| `shader/fremd` | übernommene Shader mit Lizenz und Herkunft |
| `docs/ki` | Stand, Wunschliste, Logbuch, Vorlage für Prompts |
| `docs/integration` | Einbau je Spielprojekt |
| `docs/etappen` | Berichte mit Messwerten und Fotos |

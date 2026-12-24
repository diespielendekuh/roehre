# Einbau je Spielprojekt

Je Spiel eine Datei `<projekt>.md`: wie roehre dort eingebaut ist, welche Einstellungen und
Voreinstellungen das Spiel nutzt, welche Besonderheiten es hat (Auflösung, Pixel-
Seitenverhältnis, Renderer, Menü, HDR) und welche Wünsche offen sind. Wer roehre ändert, sieht
hier, welche Spiele betroffen sein können.

| Projekt | Datei | Stand |
|---|---|---|
| Terranigma PC-Port | [terranigma.md](terranigma.md) | noch nicht eingebaut |
| Ghost Return (Goemon's Great Adventure, N64), C++ mit RT64 (D3D12) | [ghost-return.md](ghost-return.md) | eingebaut (2026-11-10): flach und 3D-Raum über den Zeichen-Hook von RT64 |
| Mission: Impossible (N64), C++ mit RT64 (D3D12/Vulkan) | [mission-impossible.md](mission-impossible.md) | eingebaut (flach und 3D-Raum); Umstellung auf die Szene `herbst` siehe unten |

## Umstellung auf den Stand vom 24.12.2026 (Szene `herbst`)

Für jedes Spiel, das schon einen älteren Stand eingebaut hat:

1. `roehre.dll`/`roehre` **und den ganzen Ordner `shader/`** zusammen erneuern; alte Shader mit
   neuer DLL (oder umgekehrt) laufen nicht.
2. **Alte Einstellungen:** Mit `version = 1` gespeicherte Texte stellt roehre selbst um. Speichert
   das Spiel ohne `version` oder einzelne Schlüssel im eigenen Format, muss es
   `raum.rohpixel = true` einmalig verwerfen (alter Standard; in der neuen Szene grob).
3. **Menü.** Alles steht samt deutschen und englischen Texten in `roehre_katalog_json`. Bewährte
   Aufteilung:
   - *Oben, für alle:* Darstellung (aus / nur Filter / 3D-Raum), Filter (`voreinstellungen`),
     **Stimmung** (`raumstimmungen`, dazu „Eigene“), Nähe und Lage im Fenster (`festwerte` und
     Regler), Kameraschwenk, **`raum.bildhelligkeit`** (wie hell das Spielbild ist),
     **`raum.bildlicht`** (wie stark der Fernseher ins Zimmer leuchtet), `raum.helligkeit`,
     `raum.qualitaet`.
   - *Ausklappbar:* die übrigen Optionen der Gruppe `raum` und die Filtergruppen.
   - Optionen, deren `wirkt_wenn` nicht zutrifft, ausgrauen oder weglassen.
   - Ein Knopf „Zurücksetzen“ je Gruppe (`standard` aus dem Katalog).
4. **Zeit:** `roehre_austausch_zeichnen` eine fortlaufende Zeit in Sekunden geben (oder −1). Sie
   treibt Wind, Tageszeit und Wetter; springt sie zurück, springt auch die Tageszeit.
5. **Konsole:** `raum.konsole` bleibt auf `keine` und wird im Menü **nicht** gezeigt. Der
   nachgebaute Nintendo 64 gefiel dem Anwender nicht (2026-11-10). Neue Gegenstände im Raum
   werden erst Standard, wenn der Anwender sie als Bild freigegeben hat.
6. **Beim ersten Einschalten** entsteht der Raum im Hintergrund, etwa eine halbe Sekunde lang
   erscheint das flache Röhrenbild. Wer das beim Start nicht zeigen will, zeichnet im
   Ladebildschirm einmal im Raum-Modus und ruft `roehre_austausch_warten` auf.
7. **Prüfen:** alle Stimmungen, jede Nähe, Fenster in 4:3, 16:9 und 21:9, Umschalten im Betrieb,
   Neustart mit alten Einstellungen, Bildzeit auf einer schwächeren Karte mit `sparsam`.

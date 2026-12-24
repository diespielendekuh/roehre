# Leistung von roehre

- Grafikkarte: NVIDIA GeForce RTX 5070 Ti (Vulkan)
- Methode: Zeitstempel der Grafikkarte (reine GPU-Zeit) · 90 Bilder je Fall, Median (95-%-Wert in Klammern), Millisekunden je Bild
- Spielbild 320×240; Budget bei 60 Hz: 16,7 ms je Bild für alles (Spiel + roehre)
- roehre-Version 0.1.0

## 3D-Raum (Voreinstellung `wohnzimmer-90er-composite`, Kamera Standard)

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

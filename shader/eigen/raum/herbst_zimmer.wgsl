// roehre – Raumszene »herbst«: das Zimmer mit Fernseher, Fensterscheibe, Kerze, Dampf, Staub.
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// Steht hinter roehre_maske.wgsl und herbst_gemeinsam.wgsl. Ziele: HDR-Farbe (Alpha = Abstand
// zur Kamera, negativ = leuchtet selbst) und eine Maske (1 = Bild auf der Röhre), damit die
// Nachbearbeitung das Spielbild in Ruhe lässt.
//
// Licht je Punkt:
//   * vorberechnet je Ecke (herbst/licht.rs): zurückgeworfenes Licht der Lampe, das Fenster
//     samt Rückwurf, zurückgeworfenes Bildlicht, die Kerze
//   * hier: Lampe, Bildschirm (vier Felder mit ihren echten Farben) und Sonne/Mond direkt, mit
//     Schattenkarten; Spiegelungen von Bild, Fenster, Lampe und Zimmer

@group(0) @binding(1) var<uniform> maske: RoehreMaske;
@group(0) @binding(2) var farben: texture_2d_array<f32>;
@group(0) @binding(3) var eigenschaften: texture_2d_array<f32>;
@group(0) @binding(4) var kachel: sampler;
@group(0) @binding(5) var bildschirm: texture_2d<f32>;
@group(0) @binding(6) var rand: sampler;
@group(0) @binding(7) var lampenkarte: texture_depth_2d;
@group(0) @binding(8) var vergleich: sampler_comparison;
@group(0) @binding(9) var bildkarte: texture_depth_2d;
@group(0) @binding(10) var sonnenkarte: texture_depth_2d;
@group(0) @binding(11) var aussenbild: texture_2d<f32>;

struct Ecke {
    @location(0) lage: vec3<f32>,
    @location(1) normale: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) material: u32,
    @location(4) wind: f32,
    // vorberechnet: (Lampe indirekt, frei sichtbar), (Fenster, Kerze), (Bild indirekt, –)
    @location(5) licht0: vec4<f32>,
    @location(6) licht1: vec4<f32>,
    @location(7) licht2: vec4<f32>,
};

struct Zwischen {
    @invariant @builtin(position) pos: vec4<f32>,
    @location(0) welt: vec3<f32>,
    @location(1) normale: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) @interpolate(flat) material: u32,
    @location(4) licht0: vec4<f32>,
    @location(5) licht1: vec4<f32>,
    @location(6) licht2: vec4<f32>,
};

fn bewegt(e: Ecke) -> vec3<f32> {
    if (e.wind <= 0.0) { return e.lage; }
    // Vorhang im Luftzug der alten Fenster: oben fest, unten eine Handbreit
    let t = welt.auge.w;
    let tief = clamp((2.36 - e.lage.y) / 2.3, 0.0, 1.0);
    let k = e.wind * tief * tief * welt.leben.x * (0.35 + 1.3 * welt.leben.y);
    let z = 0.020 * sin(t * 0.52 + e.lage.x * 3.1) + 0.009 * sin(t * 0.93 + e.lage.x * 7.0 + e.lage.y * 1.6);
    return e.lage + vec3<f32>(0.006 * sin(t * 0.41 + e.lage.y * 2.0), 0.0, z) * k;
}

const WEG: vec4<f32> = vec4<f32>(0.0, 0.0, -2.0, 1.0);

@vertex
fn lampe_schatten(e: Ecke) -> @builtin(position) vec4<f32> {
    if (e.material == M_LAMPENSCHIRM || e.material == M_GLUEHBIRNE || e.material == M_SCHEIBE) { return WEG; }
    return welt.lampe_sicht * vec4<f32>(e.lage, 1.0);
}

@vertex
fn bild_schatten_ecke(e: Ecke) -> @builtin(position) vec4<f32> {
    if (e.material == M_BILDROEHRE || e.material == M_SCHEIBE) { return WEG; }
    return welt.bild_sicht * vec4<f32>(e.lage, 1.0);
}

@vertex
fn sonne_schatten(e: Ecke) -> @builtin(position) vec4<f32> {
    if (e.material == M_SCHEIBE || e.material == M_BILDROEHRE) { return WEG; }
    return welt.sonne_sicht * vec4<f32>(bewegt(e), 1.0);
}

@vertex
fn zimmer_ecke(e: Ecke) -> Zwischen {
    let p = bewegt(e);
    return Zwischen(welt.ansicht * vec4<f32>(p, 1.0), p, e.normale, e.uv, e.material, e.licht0, e.licht1, e.licht2);
}

struct Vor {
    @invariant @builtin(position) pos: vec4<f32>,
};

// Vorlauf: nur die Tiefe. Danach rechnet das (teure) Licht je Bildpunkt nur einmal, statt auch
// für alles, was gleich wieder verdeckt wird. Ausgeschnittene Flächen kommen erst im Hauptlauf.
@vertex
fn vor_ecke(e: Ecke) -> Vor {
    if (e.material == M_BILDROEHRE || e.material == M_BLATT || e.material == M_BUECHER || e.material == M_BESCHRIFTUNG
        || e.material == M_SKALA || e.material == M_KANALSKALA) { return Vor(WEG); }
    return Vor(welt.ansicht * vec4<f32>(bewegt(e), 1.0));
}

// ---------------------------------------------------------------- Schatten

// Zwölf Punkte auf einer Spirale, je Pixel gedreht: weiche Schattenränder ohne Stufen
fn spirale(i: i32, n: f32, dreh: f32) -> vec2<f32> {
    let r = sqrt((f32(i) + 0.5) / n);
    let w = f32(i) * 2.39996323 + dreh;
    return vec2<f32>(cos(w), sin(w)) * r;
}

fn proben() -> i32 {
    return select(select(6, 10, welt.regler.z > 0.5), 16, welt.regler.z > 1.5);
}

fn lampe_frei(p: vec3<f32>, n: vec3<f32>, dreh: f32) -> f32 {
    let q = welt.lampe_sicht * vec4<f32>(p + n * 0.010, 1.0);
    let ndc = q.xyz / q.w;
    if (q.w <= 0.0 || ndc.z > 1.0 || any(abs(ndc.xy) > vec2<f32>(1.0))) { return 1.0; }
    let uv = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
    let k = proben();
    // die Öffnung des Schirms ist die Lichtquelle: je weiter weg, desto schmaler im Bild der Karte
    let r = 0.011 / max(q.w, 0.4);
    // erst die vier äußeren Punkte: sind sie sich einig, liegt der Punkt ganz im Licht oder ganz
    // im Schatten (das gilt für fast das ganze Bild)
    var s = 0.0;
    for (var i = k - 4; i < k; i++) {
        s += textureSampleCompareLevel(lampenkarte, vergleich, uv + spirale(i, f32(k), dreh) * r, ndc.z - 0.0012);
    }
    if (s < 0.001 || s > 3.999) { return s * 0.25; }
    for (var i = 0; i < k - 4; i++) {
        s += textureSampleCompareLevel(lampenkarte, vergleich, uv + spirale(i, f32(k), dreh) * r, ndc.z - 0.0012);
    }
    return s / f32(k);
}

fn bild_frei(p: vec3<f32>, n: vec3<f32>, dreh: f32) -> f32 {
    if (p.z > welt.bild_mitte.z - 0.045) { return 1.0; }
    let q = welt.bild_sicht * vec4<f32>(p + n * 0.006, 1.0);
    let ndc = q.xyz / q.w;
    if (q.w <= 0.0 || ndc.z > 1.0 || any(abs(ndc.xy) > vec2<f32>(1.0))) { return 1.0; }
    let uv = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
    let k = proben();
    // der Bildschirm ist breit: der Halbschatten auch
    let r = 0.0085 / max(q.w, 0.15);
    // erst die vier äußeren Punkte: sind sie sich einig, liegt der Punkt ganz im Licht oder ganz
    // im Schatten (das gilt für fast das ganze Bild)
    var s = 0.0;
    for (var i = k - 4; i < k; i++) {
        s += textureSampleCompareLevel(bildkarte, vergleich, uv + spirale(i, f32(k), dreh) * r, ndc.z - 0.0008);
    }
    if (s < 0.001 || s > 3.999) { return s * 0.25; }
    for (var i = 0; i < k - 4; i++) {
        s += textureSampleCompareLevel(bildkarte, vergleich, uv + spirale(i, f32(k), dreh) * r, ndc.z - 0.0008);
    }
    return s / f32(k);
}

fn sonne_frei(p: vec3<f32>, dreh: f32) -> f32 {
    let q = welt.sonne_sicht * vec4<f32>(p, 1.0);
    if (any(abs(q.xy) > vec2<f32>(1.0)) || q.z > 1.0) { return 0.0; }
    let uv = vec2<f32>(q.x * 0.5 + 0.5, 0.5 - q.y * 0.5);
    let k = proben();
    // Halbschatten: am Fensterrahmen 1 cm, dazu das weiche Licht der dunstigen Luft
    let r = 0.0045 + 0.008 * welt.dunst.w;
    // erst die vier äußeren Punkte: sind sie sich einig, liegt der Punkt ganz im Licht oder ganz
    // im Schatten (das gilt für fast das ganze Bild)
    var s = 0.0;
    for (var i = k - 4; i < k; i++) {
        s += textureSampleCompareLevel(sonnenkarte, vergleich, uv + spirale(i, f32(k), dreh) * r, q.z - 0.0010);
    }
    if (s < 0.001 || s > 3.999) { return s * 0.25; }
    for (var i = 0; i < k - 4; i++) {
        s += textureSampleCompareLevel(sonnenkarte, vergleich, uv + spirale(i, f32(k), dreh) * r, q.z - 0.0010);
    }
    return s / f32(k);
}

// ---------------------------------------------------------------- Bild der Röhre

// Der Raum wird belichtet (nachbild.w) und mit einem filmischen Tonwert abgebildet. Damit das
// Spielbild trotzdem so hell auf dem Schirm des Spielers steht wie im flachen Modus, wird seine
// Strahldichte aus der Umkehrung beider Schritte berechnet (Rückmeldung vom 2026-11-10: das Bild
// fraß aus). Bis 0,8 unverändert, darüber eine weiche Schulter gegen 1.
fn bild_schulter(v: vec3<f32>) -> vec3<f32> {
    let knie = vec3<f32>(0.8);
    let oben = knie + 0.2 * (vec3<f32>(1.0) - exp(-(max(v, knie) - knie) / 0.2));
    return select(v, oben, v > knie);
}

fn tonwert_umkehr(y_roh: vec3<f32>) -> vec3<f32> {
    let y = clamp(y_roh, vec3<f32>(0.0), vec3<f32>(0.985));
    let a = vec3<f32>(2.51) - 2.43 * y;
    let b = vec3<f32>(0.03) - 0.59 * y;
    return (-b + sqrt(b * b + 4.0 * a * 0.14 * y)) / (2.0 * a);
}

fn bild_strahldichte(soll: vec3<f32>) -> vec3<f32> {
    return tonwert_umkehr(bild_schulter(soll)) / max(welt.nachbild.w, 0.01);
}

// Mittlere Farbe des Bildes, wie sie ins Zimmer leuchtet
fn bildlicht(uv: vec2<f32>, stufe: f32) -> vec3<f32> {
    return textureSampleLevel(bildschirm, rand, uv, stufe).rgb * welt.bild_mitte.w * welt.bild_halb.w;
}

// Spiegelung des laufenden Bilds in einer Fläche: Strahl trifft die Ebene der Röhre
fn bild_spiegel(p: vec3<f32>, r: vec3<f32>, rauheit: f32) -> vec3<f32> {
    let ebene = welt.bild_mitte.z - 0.008;
    if (r.z < 0.02 || p.z > ebene) { return vec3<f32>(0.0); }
    let t = (ebene - p.z) / r.z;
    let h = p + r * t;
    let q = (h.xy - welt.bild_mitte.xy) / welt.bild_halb.xy;
    // Zerstreuung: raue Flächen sehen einen Kreis, der mit dem Weg wächst
    let weite = rauheit * rauheit * t * 1.1 / welt.bild_halb.y + 0.012;
    let uv = vec2<f32>(q.x * 0.5 + 0.5, 0.5 - q.y * 0.5);
    let ein = smoothstep(1.0 + weite, 1.0 - weite, abs(q.x)) * smoothstep(1.0 + weite, 1.0 - weite, abs(q.y));
    let stufe = clamp(welt.bild_halb.z + log2(clamp(weite, 0.004, 1.0)), 0.0, welt.bild_halb.z);
    return textureSampleLevel(bildschirm, rand, clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0)), stufe).rgb * welt.bild_mitte.w * ein * smoothstep(0.02, 0.12, r.z);
}

// Der Rahmen um das Glas fängt das Bild auf: jeder Punkt sieht den gegenüberliegenden Rand,
// an der Glaskante gespiegelt, nach außen schnell unschärfer und schwächer.
fn rahmen_schein(p: vec3<f32>, n: vec3<f32>, rauheit: f32) -> vec3<f32> {
    let vor = welt.bild_mitte.z - p.z;
    if (vor < -0.035 || vor > 0.12) { return vec3<f32>(0.0); }
    let q = p.xy - welt.bild_mitte.xy;
    let aussen = max(abs(q) - welt.bild_halb.xy, vec2<f32>(0.0));
    let weit = length(aussen);
    if (weit > 0.16) { return vec3<f32>(0.0); }
    let innen = sign(q) * (min(abs(q), welt.bild_halb.xy) - aussen * 0.9);
    let uv = vec2<f32>(0.5, 0.5) + innen / welt.bild_halb.xy * vec2<f32>(0.5, -0.5);
    // Richtung vom Punkt zu der Stelle im Bild, die er vor allem sieht
    let zu = normalize(vec3<f32>(innen - q, max(vor, 0.0) + 0.012));
    let stufe = clamp(welt.bild_halb.z + log2(clamp((0.35 + rauheit) * (weit + 0.02) / welt.bild_halb.y, 0.01, 1.0)), 0.0, welt.bild_halb.z);
    let b = textureSampleLevel(bildschirm, rand, uv, stufe).rgb * welt.bild_mitte.w * welt.bild_halb.w;
    return b * clamp(dot(n, zu) + 0.12, 0.0, 1.0) * exp(-weit * 26.0);
}

// ---------------------------------------------------------------- Zimmer als Spiegelbild

// Was eine glänzende Fläche vom Zimmer sieht: Strahl bis zur Wand, dort grob beleuchtet. Dazu
// das Fenster und – nur im Spiegel – ein zweites Fenster hinter dem Betrachter.
fn raum_spiegel(p: vec3<f32>, r: vec3<f32>, weich: f32) -> vec3<f32> {
    let lo = vec3<f32>(-2.4, 0.0, -4.6);
    let hi = vec3<f32>(2.4, 2.6, 1.05);
    let q = clamp(p, lo + vec3<f32>(0.002), hi - vec3<f32>(0.002));
    let sicher = select(r, vec3<f32>(1e-5), abs(r) < vec3<f32>(1e-5));
    let t3 = (select(lo, hi, r > vec3<f32>(0.0)) - q) / sicher;
    let t = min(t3.x, min(t3.y, t3.z));
    let h = q + r * t;
    var albedo = vec3<f32>(0.155, 0.120, 0.085);
    var n = vec3<f32>(0.0, 0.0, -sign(r.z));
    if (t == t3.y) {
        n = vec3<f32>(0.0, -sign(r.y), 0.0);
        albedo = select(vec3<f32>(0.075, 0.045, 0.028), vec3<f32>(0.30, 0.28, 0.24), r.y > 0.0);
    } else if (t == t3.x) {
        n = vec3<f32>(-sign(r.x), 0.0, 0.0);
    }
    let zl = welt.lampe.xyz - h;
    let dl = dot(zl, zl);
    let l = zl * inverseSqrt(dl);
    let fm = vec3<f32>(-1.21, 1.54, 1.05) - h;
    let df = dot(fm, fm);
    var licht = welt.lampe_farbe.rgb * (schirm(l) * max(dot(n, l), 0.0) / (dl + 0.10) + 0.030);
    licht += welt.fenster.rgb * (0.03 + 0.65 * max(dot(n, fm * inverseSqrt(df)), 0.0) * max(fm.z, 0.0) * inverseSqrt(df) / (df + 0.7));
    var c = albedo * licht;
    let k = 0.012 + weich * 0.25;
    if (r.z > 0.0 && t == t3.z) {
        let d = min(min(h.x - FENSTER.x, FENSTER.y - h.x), min(h.y - FENSTER.z, FENSTER.w - h.y));
        let rahmen = smoothstep(0.02, 0.02 + k, abs(h.x + 1.21)) * smoothstep(0.02, 0.02 + k, abs(h.y - 1.80));
        c = mix(c, welt.horizont.rgb * 0.7 + welt.zenit.rgb * 0.3 + welt.glut.rgb * 0.3, smoothstep(0.0, k, d) * mix(rahmen, 0.85, weich));
    } else if (r.z < 0.0 && t == t3.z) {
        let d = min(min(h.x - 0.35, 1.75 - h.x), min(h.y - 0.92, 2.18 - h.y));
        let rahmen = smoothstep(0.02, 0.02 + k, abs(h.x - 1.05)) * smoothstep(0.02, 0.02 + k, abs(h.y - 1.72));
        c = mix(c, welt.fenster.rgb * 0.22, smoothstep(0.0, k, d) * mix(rahmen, 0.85, weich) * mix(1.0, 0.22, clamp(weich * 1.5, 0.0, 1.0)));
    }
    // die Lampe selbst: Kegel des Schirms
    let zs = max(dot(r, normalize(welt.lampe.xyz - p)), 0.0);
    let eng = mix(900.0, 24.0, clamp(weich * 1.4, 0.0, 1.0));
    c += welt.lampe_farbe.rgb * pow(zs, eng) * mix(0.30, 0.05, clamp(weich * 1.4, 0.0, 1.0));
    return c;
}

// ---------------------------------------------------------------- Fensterscheibe

// Eine Lage Tropfen: je Zelle höchstens einer. Ergebnis: Ablenkung (xy), Deckung (z)
fn tropfen(p: vec2<f32>, g: f32, menge: f32, saat: f32) -> vec3<f32> {
    let q = p / g;
    let zelle = floor(q);
    let z = wuerfel(zelle + saat);
    if (z > menge) { return vec3<f32>(0.0); }
    let c = vec2<f32>(wuerfel(zelle + saat + 3.1), wuerfel(zelle + saat + 5.7)) * 0.44 + 0.28;
    let r = 0.10 + 0.17 * wuerfel(zelle + saat + 9.3);
    var d = fract(q) - c;
    d.y *= 0.82 + 0.25 * step(0.0, d.y);
    let l = length(d) / r;
    let in_t = 1.0 - smoothstep(0.80, 1.0, l);
    return vec3<f32>(d / r * l * in_t, in_t);
}

// Laufende Tropfen: je Spalte einer, der stockt und wieder rutscht; dahinter eine klare Spur
fn laeufer(p: vec2<f32>, menge: f32) -> vec4<f32> {
    let b = 0.052;
    let sp = floor(p.x / b);
    let z = wuerfel1(sp + 71.0);
    if (z > menge) { return vec4<f32>(0.0); }
    let hoehe = 1.55;
    let lauf = welt.auge.w * welt.leben.x * (0.030 + 0.045 * wuerfel1(sp + 5.0)) + wuerfel1(sp + 13.0);
    let runde = floor(lauf);
    let s0 = lauf - runde;
    let saat = sp * 3.3 + runde * 7.9;
    // Stocken: Stufen mit weichen Übergängen
    let st = s0 * 7.0;
    let s = (floor(st) + smoothstep(0.45, 1.0, fract(st))) / 7.0;
    let y = 2.24 - s * hoehe;
    let schlinger = 0.006 * sin(p.y * 31.0 + saat) + 0.004 * sin(p.y * 67.0 + saat * 2.0);
    let x = (sp + 0.30 + 0.40 * wuerfel1(saat)) * b + schlinger;
    let r = 0.0042 + 0.0022 * wuerfel1(saat + 2.0);
    let d = vec2<f32>(p.x - x, (p.y - y) * select(0.55, 0.95, p.y < y));
    let l = length(d) / r;
    let kopf = 1.0 - smoothstep(0.80, 1.0, l);
    let spur = (1.0 - smoothstep(0.45, 0.95, abs(p.x - x) / r)) * step(y, p.y) * exp(-(p.y - y) * 2.6);
    return vec4<f32>(d / r * l * kopf + vec2<f32>((p.x - x) / r, 0.0) * spur * 0.30, kopf, spur);
}

fn scheibe(e: Zwischen, blick: vec3<f32>, entfernung: f32) -> vec3<f32> {
    let p = e.uv;
    let naesse = welt.licht_farbe.w;
    let uv = e.pos.xy / welt.ausschnitt.zw;
    var ablenkung = vec2<f32>(0.0);
    var deckung = 0.0;
    var klar = 0.0;
    if (naesse > 0.01) {
        let a = tropfen(p, 0.030, naesse * 0.55, 1.0);
        let b = tropfen(p + 0.013, 0.0155, naesse * 0.60, 21.0);
        let c = tropfen(p + 0.007, 0.0075, naesse * 0.55, 41.0);
        let l = laeufer(p, naesse * 0.62);
        ablenkung = a.xy;
        if (b.z > a.z) { ablenkung = b.xy; }
        if (c.z > max(a.z, b.z)) { ablenkung = c.xy; }
        deckung = max(a.z, max(b.z, c.z)) * (1.0 - l.w);
        ablenkung *= 1.0 - l.w;
        if (l.z > 0.02 || l.w > 0.02) { ablenkung = mix(ablenkung, l.xy, max(l.z, l.w)); }
        deckung = max(deckung, l.z);
        klar = max(l.w, deckung);
    }
    // Beschlag: kalte Nacht, Nebel und Regen lassen die unteren Ecken der Scheiben anlaufen
    let kalt = clamp(0.30 * welt.regler.w + 0.55 * welt.dunst.w + 0.60 * naesse, 0.0, 1.0);
    let feld = vec2<f32>(fract((p.x - FENSTER.x) / 0.81) - 0.5, p.y - FENSTER.z);
    let wolkig = textureSampleLevel(farben, kachel, p * 0.7, M_RAUSCHEN, 0.0).r;
    let ecke = exp(-feld.y * 5.5) * (0.35 + 1.5 * feld.x * feld.x * 2.0) + 0.10;
    let beschlag = smoothstep(0.30, 1.0, ecke * (0.55 + 0.9 * wolkig) * (0.4 + 1.1 * kalt)) * kalt * (1.0 - klar);
    // alte Scheibe: ganz leichte Wellen im Glas
    let welle = (textureSampleLevel(farben, kachel, p * vec2<f32>(0.9, 0.35), M_RAUSCHEN, 2.0).rg - 0.5) * 0.0016;
    let ort = uv + welle + ablenkung * vec2<f32>(-0.030, 0.034) * clamp(1.0 / entfernung, 0.3, 1.4);
    // Tiefenunschärfe des Parks: aus den verkleinerten Stufen, das rauscht nicht
    let fern_unscharf = clamp(1.6 + log2(max(welt.fokus.y, 0.01) / 0.3), 0.0, 3.5) * step(0.01, welt.fokus.y) * clamp(1.4 / max(welt.fokus.x, 0.3), 0.55, 1.2);
    let stufe = max(beschlag * 4.2, fern_unscharf) + deckung * 0.6;
    var c = textureSampleLevel(aussenbild, rand, clamp(ort, vec2<f32>(0.001), vec2<f32>(0.999)), stufe).rgb * 0.94;
    // Beschlag streut das Licht: heller Schleier in der Farbe des Himmels
    let schleier = welt.horizont.rgb * 0.42 + welt.zenit.rgb * 0.20 + welt.lampe_farbe.rgb * 0.0035;
    c = mix(c, c * 0.75 + schleier * 0.55, beschlag * 0.75);
    // Tropfen: oben dunkler Saum, unten heller Fleck vom Himmel
    c *= 1.0 - deckung * 0.35 * smoothstep(-0.2, 0.9, ablenkung.y);
    c += (welt.horizont.rgb * 0.5 + vec3<f32>(0.002)) * deckung * smoothstep(0.35, 0.8, -ablenkung.y);
    let cos_t = clamp(-blick.z, 0.0, 1.0);
    let n = vec3<f32>(0.0, 0.0, -1.0);
    let fres = 0.045 + 0.955 * pow(1.0 - abs(blick.z), 5.0);
    c += raum_spiegel(e.welt, reflect(blick, n), 0.05) * fres * 0.8;
    return c;
}

// ---------------------------------------------------------------- Oberfläche

fn sd_rund(q: vec2<f32>, b: vec2<f32>, r: f32) -> f32 {
    let d = abs(q) - b + vec2<f32>(r);
    return length(max(d, vec2<f32>(0.0))) + min(max(d.x, d.y), 0.0) - r;
}

// Glanzlicht einer Lichtquelle (GGX mit vereinfachter Geometrie), schon mit cos(n,l)
fn glanzlicht(n: vec3<f32>, v: vec3<f32>, l: vec3<f32>, rauheit: f32, f0: vec3<f32>) -> vec3<f32> {
    let nl = dot(n, l);
    if (nl <= 0.0) { return vec3<f32>(0.0); }
    let h = normalize(l + v);
    let nh = clamp(dot(n, h), 0.0, 1.0);
    let nv = clamp(dot(n, v), 1e-3, 1.0);
    let a = max(rauheit * rauheit, 0.004);
    let a2 = a * a;
    let d = nh * nh * (a2 - 1.0) + 1.0;
    let k = (rauheit + 1.0) * (rauheit + 1.0) / 8.0;
    let g = 1.0 / ((nl * (1.0 - k) + k) * (nv * (1.0 - k) + k));
    let f = f0 + (vec3<f32>(1.0) - f0) * pow(1.0 - clamp(dot(h, v), 0.0, 1.0), 5.0);
    return f * min(a2 / (d * d) * g * 0.25, 60.0) * nl;
}

struct Aus {
    @location(0) farbe: vec4<f32>,
    @location(1) maske: vec4<f32>,
};

const KERZENLICHT: vec3<f32> = vec3<f32>(1.0, 0.52, 0.19);
// Wie stark das Bild leuchtet, gegen die Belichtung des dunklen Zimmers abgestimmt
const BILD_KRAFT: f32 = 5.0;
// Zurückgeworfenes Licht des Bildes, weit über dem gerechneten Wert: Ohne Lampe wäre das Zimmer
// sonst schwarz (das Auge passt sich an, die Belichtung hier nicht). Neben Lampe oder Tag fällt
// es kaum auf.
const BILD_RUECK: f32 = 125.0;

@fragment
fn zimmer_farbe(e: Zwischen) -> Aus {
    let zum_punkt = e.welt - welt.auge.xyz;
    let entfernung = length(zum_punkt);
    let blick = zum_punkt / entfernung;
    var n = normalize(e.normale);
    if (dot(n, blick) > 0.0) { n = -n; }

    let duv_x = dpdx(e.uv);
    let duv_y = dpdy(e.uv);
    if (e.material == M_BILDROEHRE) {
        let a = welt.bild_halb.x / welt.bild_halb.y;
        let form = sd_rund((e.uv - 0.5) * vec2<f32>(a, 1.0) * 2.0, vec2<f32>(a, 1.0), 0.12);
        if (form > 0.0) { discard; }
        let soll = textureSampleGrad(bildschirm, rand, e.uv, duv_x, duv_y).rgb * roehre_maske(e.uv, maske) * welt.bild_mitte.w;
        // zum Glasrand hin fällt das Bild weich ab (die Röhre biegt sich weg)
        let saum = smoothstep(0.0, 0.055, -form);
        let cos_t = clamp(dot(-blick, n), 0.0, 1.0);
        let fresnel = 0.035 + 0.965 * pow(1.0 - cos_t, 5.0);
        // Die Röhre ist stärker gewölbt, als das Modell: das Spiegelbild zeigt das ganze Zimmer
        let gewoelbt = normalize(n + vec3<f32>((e.uv.x - 0.5) * 0.55, (0.5 - e.uv.y) * 0.42, 0.0));
        let spiegel = raum_spiegel(e.welt, reflect(blick, gewoelbt), 0.10) * welt.leben.w * 2.0;
        let glas = spiegel * fresnel * 1.35 + vec3<f32>(0.0024, 0.0026, 0.0028) * (0.4 + welt.leben.w);
        let c = bild_strahldichte(soll) * mix(0.35, 1.0, saum) + glas;
        return Aus(vec4<f32>(c, -entfernung), vec4<f32>(1.0, 0.0, 0.0, 1.0));
    }
    if (e.material == M_SCHEIBE) {
        return Aus(vec4<f32>(scheibe(e, blick, entfernung), -entfernung), vec4<f32>(0.0, 0.0, 0.0, 1.0));
    }

    // Material
    let tg = vec2<f32>(textureDimensions(farben));
    let uv_roh = select(e.uv, (floor(e.uv * tg) + 0.5) / tg, welt.regler.y > 0.5);
    let farbe = textureSampleGrad(farben, kachel, uv_roh, i32(e.material), duv_x, duv_y);
    if (farbe.a < 0.5) { discard; }
    let eig = textureSampleGrad(eigenschaften, kachel, uv_roh, i32(e.material), duv_x, duv_y);
    let hoehe = textureSampleGrad(eigenschaften, kachel, e.uv, i32(e.material), duv_x, duv_y).r;
    let texel_je_pixel = max(length(duv_x * tg), length(duv_y * tg));
    let relief_anteil = clamp(1.5 / max(texel_je_pixel, 1e-4) - 0.25, 0.0, 1.0);
    let n_flaeche = n;
    // Relief aus den Ableitungen der Höhe (ohne Tangenten)
    let dpx = dpdx(e.welt);
    let dpy = dpdy(e.welt);
    let dhx = dpdx(hoehe);
    let dhy = dpdy(hoehe);
    let r1 = cross(dpy, n);
    let r2 = cross(n, dpx);
    let det = dot(dpx, r1);
    let tiefe = select(0.0013, 0.0004, e.material == M_BLATT) * relief_anteil;
    if (abs(det) > 1e-12) { n = normalize(abs(det) * n - sign(det) * (dhx * r1 + dhy * r2) * tiefe); }
    // Dreht sich die Normale schneller, als ein Pixel auflösen kann, wird der Glanz breiter
    let streuung = dot(dpdx(n), dpdx(n)) + dot(dpdy(n), dpdy(n));
    let rauheit = clamp(sqrt(eig.g * eig.g + min(2.0 * streuung, 0.35)), 0.06, 1.0);

    let albedo = farbe.rgb;
    let metall = eig.b;
    let f0 = mix(vec3<f32>(0.04), albedo, metall);
    let diffus = albedo * (1.0 - metall);
    let v = -blick;
    let dreh = pixelrauschen(e.pos.xy) * 6.2831853;

    // vorberechnetes Licht; bis es fertig ist (erste Sekunden) eine ruhige Näherung
    let bild_mittel = bildlicht(vec2<f32>(0.5), welt.bild_halb.z);
    let rechnung = e.licht0.rgb * welt.lampe_farbe.rgb * 1.7 + e.licht1.rgb * welt.fenster.rgb + e.licht2.rgb * bild_mittel * BILD_RUECK
        + KERZENLICHT * e.licht1.a * welt.kerze.w * 0.0085;
    let naeherung = welt.lampe_farbe.rgb * 0.022 + welt.fenster.rgb * (0.030 + 0.030 * max(n.z, 0.0));
    let offen = mix(1.0, e.licht0.a, welt.leben.z);
    var licht = mix(naeherung, rechnung, welt.leben.z);
    // Fülllicht von der Seite des Betrachters: dort liegt ein zweites Fenster (man sieht es nur
    // als Spiegelbild in der Röhre), und die vordere Wand wirft Lampenlicht zurück. Ohne das
    // stünde die Front des Fernsehers im Schwarz.
    licht += (welt.fenster.rgb * 0.115 * max(dot(n, vec3<f32>(0.36, 0.34, -0.87)), 0.0)
        + welt.lampe_farbe.rgb * 0.044 * (0.35 + 0.65 * max(dot(n, vec3<f32>(0.62, 0.30, -0.72)), 0.0))) * offen;

    // Lampe
    let zl = welt.lampe.xyz - e.welt;
    let l = normalize(zl);
    let lampe_e = lampe_bei(e.welt);
    let nl = dot(n, l);
    var spek = vec3<f32>(0.0);
    let innen = e.material == M_LAMPENSCHIRM || e.material == M_GLUEHBIRNE;
    let durchscheinend = e.material == M_BLATT || e.material == M_VORHANG;
    if (!innen && (nl > 0.0 || durchscheinend)) {
        let frei = lampe_frei(e.welt, n_flaeche, dreh);
        licht += lampe_e * frei * max(nl, 0.0);
        spek += lampe_e * frei * glanzlicht(n, v, l, max(rauheit, 0.16), f0);
        if (e.material == M_BLATT) { licht += lampe_e * frei * max(-nl, 0.0) * vec3<f32>(0.9, 1.4, 0.4); }
        if (e.material == M_VORHANG) { licht += lampe_e * frei * max(-nl, 0.0) * 0.25; }
    }

    // Bildschirm: vier Felder mit ihren eigenen Farben
    if (e.welt.z < welt.bild_mitte.z + 0.02) {
        var b = vec3<f32>(0.0);
        let feld = welt.bild_halb.xy * 0.5;
        let flaeche = welt.bild_halb.x * welt.bild_halb.y;
        for (var i = 0; i < 4; i++) {
            let s = vec2<f32>(f32(i & 1) * 2.0 - 1.0, f32(i >> 1u) * 2.0 - 1.0);
            let z = vec3<f32>(welt.bild_mitte.xy + s * feld, welt.bild_mitte.z + 0.012) - e.welt;
            let dd = dot(z, z);
            let lb = z * inverseSqrt(dd);
            let f = max(dot(n, lb), 0.0) * max(lb.z, 0.0) * flaeche / (PI * dd + flaeche);
            b += bildlicht(vec2<f32>(0.5 + 0.25 * s.x, 0.5 - 0.25 * s.y), max(welt.bild_halb.z - 1.0, 0.0)) * f;
        }
        // unter einem Tausendstel des Lampenlichts sieht den Schatten niemand
        if (helle(b) > 2e-5) { licht += b * bild_frei(e.welt, n_flaeche, dreh) * BILD_KRAFT; }
    }

    // Sonne oder Mond durchs Fenster
    if (helle(welt.licht_farbe.rgb) > 1e-5) {
        let ns = dot(n, welt.licht.xyz);
        if (e.material == M_VORHANG) {
            // der Stoff leuchtet im Gegenlicht
            let frei = sonne_frei(e.welt + welt.licht.xyz * 0.07, dreh);
            licht += welt.licht_farbe.rgb * frei * (max(ns, 0.0) + max(-ns, 0.0) * 0.55);
        } else if (dot(n_flaeche, welt.licht.xyz) > 0.0) {
            let frei = sonne_frei(e.welt + n_flaeche * 0.012, dreh);
            licht += welt.licht_farbe.rgb * frei * max(ns, 0.0);
            spek += welt.licht_farbe.rgb * frei * glanzlicht(n, v, welt.licht.xyz, max(rauheit, 0.12), f0) * 0.5;
        }
    }
    if (e.material == M_VORHANG) {
        // Himmelslicht scheint schwach durch den Stoff, wo er vor dem Fenster hängt
        let vor = smoothstep(FENSTER.x - 0.05, FENSTER.x + 0.05, e.welt.x) * (1.0 - smoothstep(FENSTER.y - 0.05, FENSTER.y + 0.05, e.welt.x))
            * smoothstep(FENSTER.z - 0.05, FENSTER.z + 0.1, e.welt.y) * (1.0 - smoothstep(FENSTER.w - 0.1, FENSTER.w + 0.03, e.welt.y));
        licht += welt.fenster.rgb * vor * 0.13;
    }

    var c = diffus * licht + spek;

    // Spiegelungen: Zimmer, Fenster und das laufende Bild
    let r = reflect(blick, n);
    let nv = clamp(dot(n, v), 0.0, 1.0);
    let fres = f0 + (max(vec3<f32>(1.0 - rauheit), f0) - f0) * pow(1.0 - nv, 5.0);
    let schaerfe = (1.0 - rauheit) * (1.0 - rauheit);
    // blankes Metall ist gebürstet und gebogen: es zeigt keine scharfen Bilder
    let r_metall = max(rauheit, 0.62 * metall);
    c += (raum_spiegel(e.welt, r, r_metall) * offen * (0.25 + 0.75 * schaerfe)
        + bild_spiegel(e.welt, r, r_metall) * mix(0.6, 1.0, schaerfe) * mix(2.6, 0.30, metall) * welt.bild_halb.w * offen) * fres;
    c += rahmen_schein(e.welt, n, rauheit) * (0.075 + diffus * 1.2) * (1.0 - 0.6 * metall);

    // Selbstleuchten
    var leuchten = vec3<f32>(eig.a) * albedo;
    if (e.material == M_LAMPENSCHIRM) {
        // Stoffschirm von innen beleuchtet: am hellsten auf Höhe der Birne, oben und unten dunkler
        let y = e.welt.y - welt.lampe.y;
        let kern = exp(-y * y * 130.0);
        let falte = 0.82 + 0.18 * hoehe;
        leuchten = welt.lampe_farbe.rgb * albedo * (0.085 + 0.27 * kern) * falte;
    } else if (e.material == M_GLUEHBIRNE) {
        leuchten = welt.lampe_farbe.rgb * 1.6;
    } else if (e.material == M_LED_ROT || e.material == M_LED_GRUEN) {
        leuchten *= 1.5;
    } else if (e.material == M_WACHS) {
        // das Wachs glüht unter der Flamme
        leuchten = KERZENLICHT * albedo * welt.kerze.w * 1.6 * exp(-max(welt.kerze.y - 0.022 - e.welt.y, 0.0) * 42.0);
    }
    c += leuchten;
    let strahlt = max(leuchten.r, max(leuchten.g, leuchten.b)) > 0.01;
    return Aus(vec4<f32>(c, select(entfernung, -entfernung, strahlt)), vec4<f32>(0.0, 0.0, 0.0, 1.0));
}

// ---------------------------------------------------------------- Teilchen (additiv)
// Nr. 0: Kerzenflamme · 1 … 9: Dampf aus der Tasse · ab 10: Staub im Licht

struct TeilAus {
    @builtin(position) pos: vec4<f32>,
    @location(0) q: vec2<f32>,
    @location(1) @interpolate(flat) farbe: vec3<f32>,
    @location(2) @interpolate(flat) art: vec2<f32>,
};

@vertex
fn teil_ecke(@builtin(vertex_index) i: u32, @builtin(instance_index) nr: u32) -> TeilAus {
    var ecken = array<vec2<f32>, 6>(vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0));
    let c = ecken[i % 6u];
    let t = welt.auge.w * welt.leben.x;
    let k = f32(nr);
    var aus: TeilAus;
    aus.q = c;
    aus.farbe = vec3<f32>(0.0);
    aus.art = vec2<f32>(0.0, k);
    aus.pos = WEG;
    if (nr == 0u) {
        if (welt.kerze.w <= 0.0) { return aus; }
        let p = welt.kerze.xyz + welt.rechts.xyz * c.x * 0.045 + vec3<f32>(0.0, 1.0, 0.0) * (c.y * 0.045 + 0.016);
        aus.pos = welt.ansicht * vec4<f32>(p, 1.0);
        aus.farbe = vec3<f32>(welt.kerze.w);
        return aus;
    }
    if (nr < 10u) {
        if (welt.tasse.w <= 0.0) { return aus; }
        // Dampf: neun weiche Schwaden, die aufsteigen, breiter werden und vergehen
        let s = fract(t * 0.085 + k / 9.0);
        let sch = 0.016 * sin(s * 5.0 + k * 2.0 + t * 0.31) * s * 2.2 + 0.010 * sin(t * 0.23 + k);
        let p = welt.tasse.xyz + vec3<f32>(sch + 0.02 * s, 0.012 + 0.21 * s, 0.012 * sin(k * 1.7 + s * 3.0));
        let g = vec2<f32>(0.013 + 0.035 * s, 0.024 + 0.050 * s);
        aus.pos = welt.ansicht * vec4<f32>(p + welt.rechts.xyz * c.x * g.x + vec3<f32>(0.0, 1.0, 0.0) * c.y * g.y, 1.0);
        let hell = lampe_bei(p) * 0.055 + welt.fenster.rgb * 0.010 + textureSampleLevel(bildschirm, rand, vec2<f32>(0.7, 0.5), welt.bild_halb.z).rgb * welt.bild_halb.w * 0.006;
        aus.farbe = hell * smoothstep(0.0, 0.12, s) * (1.0 - s) * (1.0 - s) * welt.tasse.w;
        aus.art = vec2<f32>(1.0, k);
        return aus;
    }
    // Staub: schwebt langsam, sichtbar nur, wo Licht ihn trifft
    let h = vec3<f32>(wuerfel1(k + 0.1), wuerfel1(k + 0.4), wuerfel1(k + 0.8));
    var p = vec3<f32>(-1.9 + 3.6 * h.x, 0.45 + 1.7 * h.y, -2.2 + 3.0 * h.z);
    p += vec3<f32>(0.10 * sin(t * 0.11 + k), 0.08 * sin(t * 0.083 + k * 1.7) - 0.0, 0.10 * sin(t * 0.097 + k * 2.3));
    let q = welt.sonne_sicht * vec4<f32>(p, 1.0);
    var frei = 0.0;
    if (all(abs(q.xy) < vec2<f32>(1.0)) && q.z < 1.0) {
        frei = textureSampleCompareLevel(sonnenkarte, vergleich, vec2<f32>(q.x * 0.5 + 0.5, 0.5 - q.y * 0.5), q.z - 0.001);
    }
    let weit = length(p - welt.auge.xyz);
    let g = 0.0011 + 0.0008 * h.x;
    let funkeln = 0.55 + 0.45 * sin(t * (0.5 + h.y) + k * 3.0);
    aus.farbe = (welt.licht_farbe.rgb * frei * 0.55 + lampe_bei(p) * 0.045) * funkeln * welt.nachbild.x * smoothstep(0.35, 0.8, weit);
    aus.pos = welt.ansicht * vec4<f32>(p + (welt.rechts.xyz * c.x + welt.oben.xyz * c.y) * g * (1.0 + 0.4 * weit), 1.0);
    aus.art = vec2<f32>(2.0, k);
    return aus;
}

@fragment
fn teil_farbe(e: TeilAus) -> Aus {
    var c = vec3<f32>(0.0);
    let q = e.q;
    if (e.art.x < 0.5) {
        // Flamme: Tropfenform, unten blau und durchsichtig, Kern fast weiß
        let t = welt.auge.w * welt.leben.x;
        let y = (q.y + 0.42) * 0.95;
        let schwank = 0.10 * sin(t * 2.3) * max(y, 0.0) + 0.05 * sin(t * 5.1 + 1.0) * max(y, 0.0);
        let breit = 0.23 * sqrt(clamp(y * 3.2, 0.0, 1.0)) * (1.0 - smoothstep(0.15, 1.02, y));
        let a = abs(q.x - schwank);
        let form = (1.0 - smoothstep(breit * 0.55, breit + 0.03, a)) * smoothstep(0.0, 0.06, y) * step(y, 1.05);
        let kern = exp(-a * a * 90.0) * smoothstep(0.10, 0.35, y);
        let warm = mix(vec3<f32>(1.0, 0.42, 0.10), vec3<f32>(1.0, 0.80, 0.46), kern);
        let unten = vec3<f32>(0.06, 0.10, 0.35) * (1.0 - smoothstep(0.05, 0.22, y));
        c = (warm * smoothstep(0.08, 0.35, y) * 0.95 + unten * 0.35) * form;
        c += vec3<f32>(1.0, 0.46, 0.15) * exp(-dot(q, q) * 5.5) * 0.030 * max(1.0 - dot(q, q), 0.0);
        c *= e.farbe.r;
    } else if (e.art.x < 1.5) {
        let d = dot(q, q);
        let muster = textureSampleLevel(farben, kachel, q * 0.09 + vec2<f32>(e.art.y * 0.37, e.art.y * 0.11 - welt.auge.w * 0.012), M_RAUSCHEN, 0.0).r;
        c = e.farbe * max(1.0 - d, 0.0) * max(1.0 - d, 0.0) * smoothstep(0.30, 0.75, muster);
    } else {
        let d = dot(q, q);
        c = e.farbe * max(1.0 - d, 0.0) * max(1.0 - d, 0.0);
    }
    return Aus(vec4<f32>(c, 0.0), vec4<f32>(0.0, 0.0, 0.0, 0.0));
}

// roehre – Raumszene »herbst«: gemeinsame Werte und Funktionen aller Pässe.
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// Diese Datei steht vor herbst_aussen.wgsl, herbst_zimmer.wgsl und herbst_nach.wgsl.
//
// Koordinaten: Meter, +x rechts, +y oben, +z in die Szene hinein (Fenster und Park).
// Alle Farben sind lineare Strahldichten; 0,057 wird mittleres Grau, 0,36 fast Weiß.

struct Welt {
    ansicht: mat4x4<f32>,
    // Sicht der Lampe, des Bildschirms und der Sonne (nachts des Mondes) für ihre Schattenkarten
    lampe_sicht: mat4x4<f32>,
    bild_sicht: mat4x4<f32>,
    sonne_sicht: mat4x4<f32>,
    // dieselbe Richtung, aber weit gefasst: Schatten der Bäume im Park
    park_sicht: mat4x4<f32>,
    // Kamera (xyz), Zeit in Sekunden
    auge: vec4<f32>,
    // Kameraachsen: rechts (xyz) mit tan(halber Blickwinkel) × Seitenverhältnis,
    // oben (xyz) mit tan(halber Blickwinkel), vorn (xyz)
    rechts: vec4<f32>,
    oben: vec4<f32>,
    vorn: vec4<f32>,
    // Verschiebung des Bildausschnitts (xy), Zielgröße in Pixeln (zw)
    ausschnitt: vec4<f32>,
    // Birne (xyz), Stärke ohne Farbe
    lampe: vec4<f32>,
    // Farbe × Stärke der Lampe samt Flackern, frei
    lampe_farbe: vec4<f32>,
    // Mitte des Bildschirms (xyz), Helligkeit des Bildes
    bild_mitte: vec4<f32>,
    // halbe Breite/Höhe des Bildschirms, höchste Mip-Stufe des Röhrenbilds, Licht ins Zimmer
    bild_halb: vec4<f32>,
    // Dunst, Filmkorn, Ausgabe (1 = Ziel mit sRGB), Belichtung
    nachbild: vec4<f32>,
    // Schärfeebene (m), Tiefenunschärfe, Glühen, Vignette
    fokus: vec4<f32>,
    // Leben 0 … 1, Wind 0 … 1, Anteil des vorberechneten Lichts 0 … 1, Spiegelung im Glas
    leben: vec4<f32>,
    // Grundhelligkeit, Rohpixel, Qualität 0/1/2, Dunkelheit draußen 0 … 1
    regler: vec4<f32>,
    zenit: vec4<f32>,
    horizont: vec4<f32>,
    // Schein um die Sonne (rgb), Bewölkung
    glut: vec4<f32>,
    // Dunst draußen (rgb), Nebel 0 … 1
    dunst: vec4<f32>,
    // Licht des Fensters im Zimmer (rgb), Regen
    fenster: vec4<f32>,
    // Richtung zum Licht (Sonne/Mond) und seine Farbe, Nässe
    licht: vec4<f32>,
    licht_farbe: vec4<f32>,
    // sichtbare Sonne: Richtung, Stärke der Scheibe; Mond ebenso
    sonne: vec4<f32>,
    mond: vec4<f32>,
    // Sterne, Laternen 0 … 1, frei, frei
    nacht: vec4<f32>,
    // Kerzenflamme (xyz), Helligkeit samt Flackern
    kerze: vec4<f32>,
    // Tasse (xyz), Dampf
    tasse: vec4<f32>,
    // Laternen draußen: Lichtquelle (xyz)
    laternen: array<vec4<f32>, 3>,
};

@group(0) @binding(0) var<uniform> welt: Welt;

const PI: f32 = 3.14159265;

// Fensteröffnung (wie zimmer.rs): x0, x1, y0, y1; Ebene der Scheibe
const FENSTER: vec4<f32> = vec4<f32>(-2.02, -0.40, 0.86, 2.22);
const SCHEIBE_Z: f32 = 1.16;

// Materialnummern (wie texturen.rs)
const M_KUNSTSTOFF_SCHWARZ: u32 = 1u;
const M_BLATT: u32 = 10u;
const M_LAMPENSCHIRM: u32 = 17u;
const M_GLUEHBIRNE: u32 = 20u;
const M_LED_ROT: u32 = 21u;
const M_BILDROEHRE: u32 = 26u;
const M_BUECHER: u32 = 32u;
const M_BESCHRIFTUNG: u32 = 35u;
const M_SKALA: u32 = 36u;
const M_KANALSKALA: u32 = 38u;
const M_LED_GRUEN: u32 = 39u;
const M_LAUB: u32 = 57u;
const M_BODEN: u32 = 58u;
const M_LATERNENGLAS: u32 = 59u;
const M_SCHEIBE: u32 = 60u;
const M_WACHS: u32 = 61u;
const M_VORHANG: u32 = 63u;
const M_RAUSCHEN: i32 = 65;

struct VollAus { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };

@vertex
fn voll_ecke(@builtin(vertex_index) i: u32) -> VollAus {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return VollAus(vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0), vec2<f32>(p.x, 1.0 - p.y));
}

fn helle(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

fn wuerfel(p: vec2<f32>) -> f32 {
    var q = fract(vec3<f32>(p.xyx) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

fn wuerfel1(n: f32) -> f32 {
    return wuerfel(vec2<f32>(n, n * 0.37 + 11.3));
}

// Rauschen nach Jimenez: je Pixel ein Winkel, benachbarte Pixel verschieden
fn pixelrauschen(p: vec2<f32>) -> f32 {
    return fract(52.9829189 * fract(dot(p, vec2<f32>(0.06711056, 0.00583715))));
}

// Blickrichtung zu einer Stelle im Bild (uv 0 … 1, oben links = 0)
fn blickrichtung(uv: vec2<f32>) -> vec3<f32> {
    let n = vec2<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0) - welt.ausschnitt.xy;
    return normalize(welt.vorn.xyz + welt.rechts.xyz * n.x * welt.rechts.w + welt.oben.xyz * n.y * welt.oben.w);
}

// Schirm der Stehlampe: nach oben und unten offen, seitlich dämpft der Stoff (wie licht.rs).
// `l` zeigt vom Punkt zur Birne.
fn schirm(l: vec3<f32>) -> f32 {
    return 0.13 + 0.87 * max(smoothstep(0.50, 0.60, l.y), smoothstep(0.76, 0.84, -l.y));
}

fn lampe_bei(p: vec3<f32>) -> vec3<f32> {
    let d = welt.lampe.xyz - p;
    let dd = dot(d, d);
    return welt.lampe_farbe.rgb * schirm(d * inverseSqrt(dd)) / (dd + 0.04);
}

// Wind: Böen laufen als langsame Welle über den Park, dazwischen wird es ruhiger
fn boe(p: vec3<f32>) -> f32 {
    let t = welt.auge.w;
    let w = 0.55 + 0.30 * sin(t * 0.19 + p.x * 0.10 + p.z * 0.07) + 0.22 * sin(t * 0.47 + p.x * 0.17 - p.z * 0.05);
    return max(w, 0.12) * welt.leben.x * welt.leben.y * 2.0;
}

// Wolken: zwei Lagen Rauschen, die langsam ziehen. Ergebnis 0 … 1 (Deckung).
fn wolken_ort(d: vec3<f32>) -> vec2<f32> {
    let h = max(d.y, 0.0) + 0.16;
    return vec2<f32>(d.x, d.z) / h * 0.10 + vec2<f32>(welt.auge.w * 0.0016 * welt.leben.x, 0.0);
}

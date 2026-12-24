// roehre – Raumszene »herbst«: Dunst mit Lichtstrahlen, Glühen, Tonwert, Farbstimmung, Korn.
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// 1. `dunst_farbe`   ein Viertel der Auflösung: Licht von Lampe, Fenster und Bildschirm, das
//                    die Luft im Zimmer zurückstreut
// 2. `hell_farbe`    helle Anteile, auf ein Viertel verkleinert; `mip_ab`/`mip_auf` bauen
//                    daraus fünf Stufen und legen sie wieder übereinander (Glühen)
// 3. `nach_farbe`    alles zusammen, in die Ausgabe

@group(0) @binding(1) var hdr: texture_2d<f32>;
@group(0) @binding(2) var weich: sampler;
@group(0) @binding(3) var glut_bild: texture_2d<f32>;
@group(0) @binding(4) var dunst_bild: texture_2d<f32>;
@group(0) @binding(5) var maskenbild: texture_2d<f32>;
@group(0) @binding(6) var sonnenkarte: texture_depth_2d;
@group(0) @binding(7) var vergleich: sampler_comparison;
@group(0) @binding(8) var lampenkarte: texture_depth_2d;
@group(0) @binding(9) var bildschirm: texture_2d<f32>;

fn sonne_sicht(p: vec3<f32>) -> f32 {
    let q = welt.sonne_sicht * vec4<f32>(p, 1.0);
    if (any(abs(q.xy) > vec2<f32>(1.0)) || q.z > 1.0) { return 0.0; }
    // Die Strahlenbündel laufen zum Fensterrand weich aus: der Himmel um die Sonne leuchtet mit
    let h = p + welt.licht.xyz * ((1.05 - p.z) / max(welt.licht.z, 0.05));
    let rand = min(min(h.x - FENSTER.x, FENSTER.y - h.x), min(h.y - FENSTER.z, FENSTER.w - h.y));
    return textureSampleCompareLevel(sonnenkarte, vergleich, vec2<f32>(q.x * 0.5 + 0.5, 0.5 - q.y * 0.5), q.z - 0.001) * smoothstep(-0.02, 0.34, rand);
}

fn lampe_sicht(p: vec3<f32>) -> f32 {
    let q = welt.lampe_sicht * vec4<f32>(p, 1.0);
    let ndc = q.xyz / q.w;
    if (q.w <= 0.0 || ndc.z > 1.0 || any(abs(ndc.xy) > vec2<f32>(1.0))) { return 1.0; }
    return textureSampleCompareLevel(lampenkarte, vergleich, vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5), ndc.z - 0.001);
}

// Streuung nach vorn (Henyey-Greenstein, auf 1 im Mittel)
fn vorwaerts(c: f32, g: f32) -> f32 {
    let k = 1.0 + g * g - 2.0 * g * c;
    return (1.0 - g * g) / (k * sqrt(k));
}

@fragment
fn dunst_farbe(e: VollAus) -> @location(0) vec4<f32> {
    if (welt.nachbild.x <= 0.0 || welt.regler.z < 0.5) { return vec4<f32>(0.0, 0.0, 0.0, 1.0); }
    let voll = vec2<f32>(textureDimensions(hdr));
    let p = vec2<i32>(e.uv * voll);
    let a = abs(textureLoad(hdr, p, 0).a);
    let d = blickrichtung(e.uv);
    // bis zur Fläche, höchstens bis zur Fensterscheibe
    var weit = min(a, 6.5);
    if (d.z > 0.01) { weit = min(weit, (SCHEIBE_Z - welt.auge.z) / d.z); }
    let schritte = select(14, 26, welt.regler.z > 1.5);
    let ds = weit / f32(schritte);
    let start = pixelrauschen(e.pos.xy) * ds;
    let cs = dot(d, welt.licht.xyz);
    let sonne = welt.licht_farbe.rgb * vorwaerts(cs, 0.35) * 0.20;
    let bild = textureSampleLevel(bildschirm, weich, vec2<f32>(0.5), welt.bild_halb.z).rgb * welt.bild_mitte.w * welt.bild_halb.w;
    let flaeche = 4.0 * welt.bild_halb.x * welt.bild_halb.y;
    var s = vec3<f32>(0.0);
    for (var i = 0; i < schritte; i++) {
        let q = welt.auge.xyz + d * (start + f32(i) * ds);
        // Schwaden: der Dunst ist nicht überall gleich dicht
        let f = 0.75 + 0.35 * sin(q.x * 3.1 + welt.auge.w * 0.05 * welt.leben.x) * sin(q.y * 4.3 - q.z * 2.0);
        // Halbschatten: die Sonne ist eine Scheibe, der Baumstamm steht Meter vor dem Fenster
        let hw = f32(i) * 2.39996323 + start * 40.0;
        let hr = 0.11 * sqrt(fract(f32(i) * 0.618034 + 0.31));
        var l = sonne * sonne_sicht(q + vec3<f32>(cos(hw) * hr, sin(hw) * hr, 0.0));
        l += lampe_bei(q) * lampe_sicht(q) * 0.22;
        let z = welt.bild_mitte.xyz - q;
        let dd = dot(z, z);
        l += bild * max(z.z, 0.0) * inverseSqrt(dd) * flaeche / (PI * dd + flaeche) * 0.55;
        l += welt.fenster.rgb * 0.035;
        s += l * f;
    }
    let dichte = 0.11 * welt.nachbild.x;
    return vec4<f32>(s * ds * dichte, exp(-weit * dichte * 0.55));
}

@fragment
fn hell_farbe(e: VollAus) -> @location(0) vec4<f32> {
    // 4×4-Block über vier bilineare Abtastungen je Quadrant; einzelne sehr helle Punkte werden
    // gedämpft (sonst flimmert das Glühen)
    let voll = vec2<i32>(textureDimensions(hdr));
    let basis = vec2<i32>(floor(e.pos.xy)) * 4;
    var summe = vec3<f32>(0.0);
    var gewicht = 0.0;
    for (var y = 0; y < 4; y++) {
        for (var x = 0; x < 4; x++) {
            let f = textureLoad(hdr, min(basis + vec2<i32>(x, y), voll - vec2<i32>(1)), 0);
            let l = helle(f.rgb);
            let anteil = select(smoothstep(0.5, 1.2, l), smoothstep(0.02, 0.30, l), f.a < 0.0);
            let w = 1.0 / (1.0 + l);
            summe += min(f.rgb, vec3<f32>(3.0)) * anteil * w;
            gewicht += w;
        }
    }
    return vec4<f32>(summe / gewicht, 1.0);
}

@fragment
fn mip_ab(e: VollAus) -> @location(0) vec4<f32> {
    let t = 1.0 / vec2<f32>(textureDimensions(hdr));
    var s = textureSampleLevel(hdr, weich, e.uv, 0.0).rgb * 0.25;
    s += textureSampleLevel(hdr, weich, e.uv + vec2<f32>(t.x, t.y), 0.0).rgb * 0.125;
    s += textureSampleLevel(hdr, weich, e.uv + vec2<f32>(-t.x, t.y), 0.0).rgb * 0.125;
    s += textureSampleLevel(hdr, weich, e.uv + vec2<f32>(t.x, -t.y), 0.0).rgb * 0.125;
    s += textureSampleLevel(hdr, weich, e.uv + vec2<f32>(-t.x, -t.y), 0.0).rgb * 0.125;
    s += textureSampleLevel(hdr, weich, e.uv + vec2<f32>(2.0 * t.x, 0.0), 0.0).rgb * 0.0625;
    s += textureSampleLevel(hdr, weich, e.uv + vec2<f32>(-2.0 * t.x, 0.0), 0.0).rgb * 0.0625;
    s += textureSampleLevel(hdr, weich, e.uv + vec2<f32>(0.0, 2.0 * t.y), 0.0).rgb * 0.0625;
    s += textureSampleLevel(hdr, weich, e.uv + vec2<f32>(0.0, -2.0 * t.y), 0.0).rgb * 0.0625;
    return vec4<f32>(s, 1.0);
}

// Hochrechnen mit einem 3×3-Zelt, wird auf die nächstgrößere Stufe addiert
@fragment
fn mip_auf(e: VollAus) -> @location(0) vec4<f32> {
    let t = 1.0 / vec2<f32>(textureDimensions(hdr));
    var s = textureSampleLevel(hdr, weich, e.uv, 0.0).rgb * 4.0;
    s += (textureSampleLevel(hdr, weich, e.uv + vec2<f32>(t.x, 0.0), 0.0).rgb + textureSampleLevel(hdr, weich, e.uv - vec2<f32>(t.x, 0.0), 0.0).rgb) * 2.0;
    s += (textureSampleLevel(hdr, weich, e.uv + vec2<f32>(0.0, t.y), 0.0).rgb + textureSampleLevel(hdr, weich, e.uv - vec2<f32>(0.0, t.y), 0.0).rgb) * 2.0;
    s += textureSampleLevel(hdr, weich, e.uv + t, 0.0).rgb + textureSampleLevel(hdr, weich, e.uv - t, 0.0).rgb;
    s += textureSampleLevel(hdr, weich, e.uv + vec2<f32>(t.x, -t.y), 0.0).rgb + textureSampleLevel(hdr, weich, e.uv + vec2<f32>(-t.x, t.y), 0.0).rgb;
    return vec4<f32>(s / 16.0, 1.0);
}

fn linear_zu_srgb(c: vec3<f32>) -> vec3<f32> {
    let c2 = max(c, vec3<f32>(0.0));
    return select(1.055 * pow(c2, vec3<f32>(1.0 / 2.4)) - 0.055, c2 * 12.92, c2 <= vec3<f32>(0.0031308));
}

fn tonwert(c: vec3<f32>) -> vec3<f32> {
    return c * (2.51 * c + 0.03) / (c * (2.43 * c + 0.59) + 0.14);
}

fn zerstreuung(a: f32, hoehe: f32) -> f32 {
    return min(welt.fokus.y * abs(a - welt.fokus.x) / max(a, 0.05) * hoehe * 0.018, hoehe * 0.010);
}

@fragment
fn nach_farbe(e: VollAus) -> @location(0) vec4<f32> {
    let groesse = vec2<f32>(textureDimensions(hdr));
    let gmax = vec2<i32>(groesse) - vec2<i32>(1);
    let p = vec2<i32>(e.uv * groesse);
    let mitte = textureLoad(hdr, p, 0);
    let bild = textureLoad(maskenbild, p, 0).r;
    let dreh = pixelrauschen(vec2<f32>(p)) * 6.2831853;
    let dm = mat2x2<f32>(cos(dreh), sin(dreh), -sin(dreh), cos(dreh));
    var c = mitte.rgb;

    // Tiefenunschärfe (scharf ist der Fernseher). Nur Punkte, die selbst unscharf sind, tragen
    // bei; helle Lichter werden zu kleinen Scheiben, weil Helles stärker zählt.
    let radius = zerstreuung(abs(mitte.a), groesse.y) * (1.0 - bild);
    if (radius > 0.6) {
        let zahl = select(select(8, 18, welt.regler.z > 0.5), 28, welt.regler.z > 1.5);
        var summe = c * (1.0 + helle(c));
        var gewicht = 1.0 + helle(c);
        for (var i = 0; i < zahl; i++) {
            let r = sqrt((f32(i) + 0.5) / f32(zahl));
            let w = f32(i) * 2.39996323;
            let o = dm * vec2<f32>(cos(w), sin(w)) * r * radius;
            let s = textureLoad(hdr, clamp(p + vec2<i32>(round(o)), vec2<i32>(0), gmax), 0);
            let g = smoothstep(0.0, 1.0, zerstreuung(abs(s.a), groesse.y) / max(radius, 1e-3)) * (1.0 + 1.5 * helle(s.rgb));
            summe += s.rgb * g;
            gewicht += g;
        }
        c = summe / gewicht;
    }

    // Kontaktschatten: liegen gegenüberliegende Nachbarn im Mittel näher als der Punkt selbst,
    // ist er verdeckt (Fugen, Kehlen, unter Kleinteilen). Das große Streulicht ist schon
    // vorberechnet, deshalb nur schwach.
    let tiefe = abs(mitte.a);
    if (mitte.a > 0.0 && tiefe < 8.0 && welt.regler.z > 0.5) {
        let rk = clamp(0.045 * groesse.y * 1.45 / tiefe, 3.0, 40.0);
        var verdeckt = 0.0;
        for (var i = 0; i < 8; i++) {
            let w = f32(i) * 0.392699 + dreh;
            let r = rk * (0.35 + 0.65 * f32((i * 5) % 8) / 7.0);
            let o = vec2<i32>(vec2<f32>(cos(w), sin(w)) * r);
            let d1 = abs(textureLoad(hdr, clamp(p + o, vec2<i32>(0), gmax), 0).a);
            let d2 = abs(textureLoad(hdr, clamp(p - o, vec2<i32>(0), gmax), 0).a);
            let vor = (tiefe - 0.5 * (d1 + d2)) / tiefe;
            let nah = step(abs(d1 - tiefe), 0.18) * step(abs(d2 - tiefe), 0.18);
            verdeckt += smoothstep(0.002, 0.02, vor) * nah;
        }
        c *= 1.0 - 0.45 * verdeckt / 8.0;
    }

    // Dunst im Zimmer: vier gedrehte Abtastungen glätten das Rauschen der Viertelauflösung.
    // Vor dem Bild bleibt nur ein Hauch: es soll lesbar bleiben.
    let td = 1.0 / vec2<f32>(textureDimensions(dunst_bild));
    var dunst = textureSampleLevel(dunst_bild, weich, e.uv, 0.0) * 0.2;
    for (var i = 0; i < 4; i++) {
        let w = f32(i) * 1.5707963 + dreh * 0.25;
        dunst += textureSampleLevel(dunst_bild, weich, e.uv + vec2<f32>(cos(w), sin(w)) * td * 1.5, 0.0) * 0.2;
    }
    let davor = mix(1.0, 0.15, bild);
    c = c * mix(1.0, dunst.a, davor) + dunst.rgb * davor;

    // Glühen
    let glut = textureSampleLevel(glut_bild, weich, e.uv, 0.0).rgb;
    c += glut * welt.fokus.z * 0.16 * mix(1.0, 0.35, bild);

    // Belichtung und Tonwert; die Helligkeit des Zimmers lässt das Spielbild unberührt
    c *= welt.nachbild.w * mix(welt.regler.x, 1.0, bild);
    c = tonwert(c);

    // Farbstimmung: leicht entsättigt, Schatten kühl, Lichter warm; Vignette
    let grau = helle(c);
    var s = mix(vec3<f32>(grau), c, 0.92);
    let schatten = 1.0 - smoothstep(0.0, 0.28, grau);
    s += vec3<f32>(-0.0030, 0.0004, 0.0042) * schatten * smoothstep(0.0, 0.02, grau);
    s *= mix(vec3<f32>(1.0), vec3<f32>(1.025, 1.0, 0.955), smoothstep(0.15, 0.7, grau));
    let d = (e.uv - 0.5) * vec2<f32>(1.0, 0.9);
    let rund = dot(d, d);
    s *= 1.0 - welt.fokus.w * (0.75 * rund + 0.9 * rund * rund);
    c = mix(s, c, bild);

    // Ausgabe in sRGB; Filmkorn liegt auf dem fertigen Bild, gleichmäßig für das Auge, und
    // verhindert zugleich Stufen in dunklen Verläufen
    var y = linear_zu_srgb(clamp(c, vec3<f32>(0.0), vec3<f32>(1.0)));
    let bildnr = floor(welt.auge.w * 24.0);
    let k1 = wuerfel(vec2<f32>(p) + vec2<f32>(fract(bildnr * 0.6180339) * 733.0, fract(bildnr * 0.7548776) * 419.0));
    let k2 = wuerfel(vec2<f32>(p) + vec2<f32>(fract(bildnr * 0.5698402) * 911.0, 57.0));
    let korn = (k1 + k2 - 1.0) * (0.0020 + 0.050 * welt.nachbild.y * (1.0 - 0.65 * smoothstep(0.1, 0.8, helle(y))) * mix(1.0, 0.25, bild));
    y = clamp(y + vec3<f32>(korn), vec3<f32>(0.0), vec3<f32>(1.0));
    if (welt.nachbild.z > 0.5) {
        // Ziel wandelt selbst nach sRGB
        return vec4<f32>(select(pow((y + 0.055) / 1.055, vec3<f32>(2.4)), y / 12.92, y <= vec3<f32>(0.04045)), 1.0);
    }
    return vec4<f32>(y, 1.0);
}

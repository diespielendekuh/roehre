// roehre – Raumszene »herbst«: der Blick aus dem Fenster und die Schattenkarte von Sonne/Mond.
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// 1. `himmel_*`  Himmel, Wolken, ferne Waldränder und Dorf (Dreieck über das ganze Bild)
// 2. `park_*`    Boden, Bäume, Laternen, Bank
// 3. `fall_*`    fallendes Laub
// 4. `regen_*`   Regenfäden
// 5. `mip_*`     verkleinerte Stufen des fertigen Bilds (Beschlag, Unschärfe)
// Das Ergebnis liegt in einer eigenen Textur mit derselben Projektion wie die Szene; die
// Fensterscheibe im Zimmer liest sie an ihrer Bildschirmstelle.

@group(0) @binding(1) var farben: texture_2d_array<f32>;
@group(0) @binding(2) var eigenschaften: texture_2d_array<f32>;
@group(0) @binding(3) var kachel: sampler;
@group(0) @binding(4) var sonnenkarte: texture_depth_2d;
@group(0) @binding(5) var vergleich: sampler_comparison;

fn rausch(uv: vec2<f32>, stufe: f32) -> vec4<f32> {
    return textureSampleLevel(farben, kachel, uv, M_RAUSCHEN, stufe);
}

// ---------------------------------------------------------------- Himmel und Ferne

fn wolkendecke(d: vec3<f32>) -> vec2<f32> {
    let q = wolken_ort(d);
    let a = rausch(q, 1.0).r;
    let b = rausch(q * 2.7 + vec2<f32>(0.37, 0.11) + a * 0.12, 1.0).r;
    let n = a * 0.68 + b * 0.32;
    // Schwelle je nach Bewölkung: 0 = blauer Himmel mit Schleiern, 1 = geschlossene Decke
    let deck = smoothstep(0.66 - 0.46 * welt.glut.w, 0.92 - 0.42 * welt.glut.w, n);
    return vec2<f32>(deck, b);
}

fn himmel(d: vec3<f32>) -> vec3<f32> {
    let h = max(d.y, 0.0);
    var c = mix(welt.horizont.rgb, welt.zenit.rgb, 1.0 - exp(-h * 4.2));
    let zs = max(dot(d, welt.sonne.xyz), 0.0);
    // Glut liegt als breites Band am Horizont und dichter um die Sonne
    let band = exp(-h * 7.0) * (0.35 + 0.65 * zs * zs);
    c += welt.glut.rgb * (band * 0.55 + pow(zs, 24.0) * 0.55 + pow(zs, 220.0) * 1.2);
    let hoch = smoothstep(0.02, 0.10, d.y);
    // Sterne: ein Punkt je Zelle, wenige hell, kaum merklich funkelnd
    if (welt.nacht.x > 0.01) {
        let q = vec2<f32>(atan2(d.x, d.z), d.y) * 170.0;
        let zelle = floor(q);
        let z = wuerfel(zelle);
        if (z > 0.955) {
            let lage = vec2<f32>(wuerfel(zelle + 7.7), wuerfel(zelle + 19.1)) * 0.6 + 0.2;
            let s = (z - 0.955) / 0.045;
            let punkt = 1.0 - smoothstep(0.03, 0.13, length(fract(q) - lage));
            c += vec3<f32>(0.75, 0.82, 1.0) * punkt * s * s * 0.28 * (0.8 + 0.2 * sin(welt.auge.w * (0.7 + 2.0 * s) + z * 900.0)) * welt.nacht.x * hoch;
        }
    }
    // Mond: Scheibe mit Meeren, Hof
    if (welt.mond.w > 0.001) {
        let cosm = dot(d, welt.mond.xyz);
        let w = acos(clamp(cosm, -1.0, 1.0));
        let r = 0.0125;
        let ort = (d - welt.mond.xyz * cosm) / r;
        let meere = 0.72 + 0.40 * rausch(ort.xy * 0.045 + 0.31, 1.0).r;
        let rund = 0.75 + 0.25 * sqrt(max(1.0 - dot(ort, ort), 0.0));
        let scheibe = (1.0 - smoothstep(r * 0.94, r * 1.02, w)) * welt.mond.w;
        c = mix(c, vec3<f32>(0.46, 0.44, 0.38) * meere * rund, scheibe);
        c += (vec3<f32>(0.030, 0.034, 0.042) * exp(-w * 26.0) + vec3<f32>(0.0085, 0.0105, 0.0150) * exp(-w * 6.0)) * welt.mond.w;
    }
    let scheibe = smoothstep(0.99980, 0.99988, dot(d, welt.sonne.xyz)) * welt.sonne.w;
    c += (welt.glut.rgb * 5.0 + vec3<f32>(0.35, 0.22, 0.10)) * scheibe;
    // Wolken: unten von der Glut angestrahlt, nachts vom Mond gesäumt
    let wd = wolkendecke(d);
    let grund = mix(welt.horizont.rgb, welt.zenit.rgb, 0.35);
    var wolke = grund * mix(1.10, 0.62, wd.x) * (0.80 + 0.45 * wd.y);
    wolke += welt.glut.rgb * (0.10 + 0.75 * pow(zs, 5.0)) * (1.0 - 0.60 * wd.x) * exp(-h * 2.2);
    let zm = max(dot(d, welt.mond.xyz), 0.0);
    wolke += vec3<f32>(0.020, 0.023, 0.030) * pow(zm, 30.0) * (1.0 - 0.7 * wd.x) * welt.mond.w;
    return mix(c, wolke, wd.x * 0.92 * smoothstep(-0.01, 0.07, d.y));
}

// Umriss eines Waldrands: Höhe über dem Horizont (Tangens) zum Azimut `a`
fn waldrand(a: f32, stufe: f32, grund: f32, huegel: f32, wipfel: f32) -> f32 {
    let g = rausch(vec2<f32>(a * 0.16 + stufe * 0.37, 0.13 + stufe * 0.21), 0.0).r - 0.5;
    // Wipfel: Rauschen in zwei Größen; Fichten stehen spitz, Laubbäume rund
    let w1 = rausch(vec2<f32>(a * 1.7 + stufe * 0.71, 0.53), 0.0).g;
    let w2 = rausch(vec2<f32>(a * 5.3 + stufe * 0.19, 0.81), 0.0).g;
    let zacke = abs(fract(a * (46.0 + 9.0 * stufe) + w1 * 2.0) - 0.5) * 2.0;
    let fichte = smoothstep(0.42, 0.62, rausch(vec2<f32>(a * 0.9 + stufe * 0.43, 0.27), 0.0).r);
    return grund + huegel * g + wipfel * (0.55 * w1 + 0.30 * w2 + 0.42 * fichte * (1.0 - zacke) * (0.6 + 0.6 * w1));
}

// Ferne: vier Waldränder hintereinander, jeder weiter hinten blasser im Dunst, dazwischen
// Nebelbänke; im zweiten liegt ein Dorf, dessen Fenster abends angehen.
fn ferne(d: vec3<f32>) -> vec4<f32> {
    let a = atan2(d.x, d.z);
    let e = d.y / max(length(d.xz), 1e-3);
    if (e > 0.42) { return vec4<f32>(0.0); }
    let nebel = welt.dunst.w;
    let weich = 0.0012;
    var c = vec4<f32>(0.0);
    let wald = vec3<f32>(0.030, 0.026, 0.018);
    let licht = welt.zenit.rgb * 0.55 + welt.horizont.rgb * 0.55 + welt.glut.rgb * 0.25;
    for (var i = 0; i < 4; i++) {
        let s = 3.0 - f32(i);        // hinten zuerst
        let grund = 0.008 + 0.017 * s;
        let h = waldrand(a, s + 1.0, grund, 0.025 + 0.022 * s, 0.042 - 0.008 * s);
        let da = 1.0 - smoothstep(h - weich, h + weich, e);
        if (da > 0.0) {
            // je weiter, desto mehr Dunst; am Fuß jedes Waldrands steht er am dichtesten
            let tiefe = 1.0 - exp(-(0.40 + 0.62 * s) * (0.42 + 2.6 * nebel));
            let fuss = exp(-max(e - (h - 0.055 - 0.02 * s), 0.0) * 30.0) * (0.35 + 0.5 * nebel);
            let ton = 0.65 + 0.7 * rausch(vec2<f32>(a * 3.1 + s, e * 4.0), 0.0).g;
            var f = wald * ton * (licht * 9.0);
            f = mix(f, welt.dunst.rgb, clamp(tiefe + fuss, 0.0, 0.97));
            if (i == 2 && welt.nacht.y > 0.01) {
                // Dorf: Zellen im Streifen unter dem Waldrand, wenige mit Licht
                let q = vec2<f32>(a * 150.0, (e - grund + 0.030) * 190.0);
                let zelle = floor(q);
                let z = wuerfel(zelle + 3.0);
                let dorf = smoothstep(0.48, 0.60, rausch(vec2<f32>(a * 0.55 + 0.2, 0.4), 0.0).r);
                if (z > 0.80 && zelle.y >= 0.0 && zelle.y < 4.0 && dorf > 0.0) {
                    let o = fract(q) - 0.5;
                    // jedes Fenster geht zu seiner Zeit an
                    let an = smoothstep(z * 0.6 - 0.35, z * 0.6 - 0.25, welt.nacht.y - 0.2);
                    let f2 = exp(-dot(o, o) * 42.0) * an * dorf;
                    f += vec3<f32>(0.60, 0.33, 0.12) * f2 * (0.5 + 0.8 * wuerfel(zelle + 9.0)) * exp(-1.6 * nebel);
                }
            }
            c = vec4<f32>(mix(c.rgb, f, da), max(c.a, da));
        }
    }
    return c;
}

// ---------------------------------------------------------------- Dunst draußen

// Licht der Laternen, das der Dunst entlang des Blicks streut (geschlossenes Integral von 1/d²)
fn laternenhof(o: vec3<f32>, d: vec3<f32>, weit: f32) -> f32 {
    var s = 0.0;
    for (var i = 0; i < 3; i++) {
        let q = o - welt.laternen[i].xyz;
        let b = dot(q, d);
        let c = dot(q, q);
        let h = sqrt(max(c - b * b, 0.0009));
        s += (atan((weit + b) / h) - atan(b / h)) / h;
    }
    return s;
}

const LATERNE: vec3<f32> = vec3<f32>(1.0, 0.56, 0.22);

fn mit_dunst(c: vec3<f32>, d: vec3<f32>, weit: f32, boden_nah: f32) -> vec3<f32> {
    let nebel = welt.dunst.w;
    let ab = max(weit - 1.5, 0.0);
    let dichte = 0.0035 + 0.085 * nebel * nebel + 0.012 * nebel + 0.016 * welt.fenster.w;
    // Bodennebel: liegt in der Senke vor dem Hang, Schwaden ziehen
    let anteil = 1.0 - exp(-ab * dichte * (1.0 + 1.6 * boden_nah));
    let zs = max(dot(d, welt.sonne.xyz), 0.0);
    let farbe = welt.dunst.rgb + welt.glut.rgb * 0.45 * pow(zs, 6.0);
    var aus = mix(c, farbe, anteil);
    aus += LATERNE * laternenhof(welt.auge.xyz, d, weit) * welt.nacht.y * (0.0035 + 0.020 * nebel + 0.010 * welt.fenster.w);
    return aus;
}

// Dreieck über das ganze Bild auf der fernen Ebene: füllt, was der Park frei lässt
@vertex
fn himmel_ecke(@builtin(vertex_index) i: u32) -> VollAus {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return VollAus(vec4<f32>(p * 2.0 - 1.0, 1.0, 1.0), vec2<f32>(p.x, 1.0 - p.y));
}

@fragment
fn himmel_farbe(e: VollAus) -> @location(0) vec4<f32> {
    let d = blickrichtung(e.uv);
    if (d.z <= 0.02) { return vec4<f32>(welt.dunst.rgb, 60.0); }
    var c = himmel(normalize(vec3<f32>(d.x, max(d.y, 0.0), d.z)));
    // Dunst am Horizont
    let e_h = max(d.y, 0.0);
    c = mix(c, welt.dunst.rgb, exp(-e_h * mix(20.0, 2.6, welt.dunst.w)) * (0.20 + 0.78 * welt.dunst.w));
    let f = ferne(d);
    c = mix(c, f.rgb, f.a);
    c += LATERNE * laternenhof(welt.auge.xyz, d, 60.0) * welt.nacht.y * (0.0035 + 0.020 * welt.dunst.w + 0.010 * welt.fenster.w);
    return vec4<f32>(c, 60.0);
}

// ---------------------------------------------------------------- Park

struct EckeA {
    @location(0) lage: vec3<f32>,
    // Normale (xyz), Flattern (w × 0,032 m)
    @location(1) normale: vec4<f32>,
    @location(2) uv: vec2<f32>,
    // Farbton (Wurzel), Material / 255
    @location(3) ton: vec4<f32>,
    // Ausschlag des Baums (m), Takt des Asts, Ausschlag des Asts (m), frei
    @location(4) wind: vec4<f32>,
    // sichtbarer Himmel, Licht der Laternen
    @location(5) licht: vec2<f32>,
};

struct ZwischenA {
    @builtin(position) pos: vec4<f32>,
    @location(0) welt: vec3<f32>,
    @location(1) normale: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) ton: vec3<f32>,
    @location(4) licht: vec2<f32>,
    @location(5) @interpolate(flat) material: u32,
};

fn park_bewegt(e: EckeA) -> vec3<f32> {
    if (e.wind.x <= 0.0 && e.wind.z <= 0.0) { return e.lage; }
    let t = welt.auge.w;
    let k = boe(e.lage);
    // der ganze Baum neigt sich mit der Böe und federt langsam nach
    let neig = e.wind.x * k * vec2<f32>(0.75 + 0.45 * sin(t * 0.83 + e.lage.z * 0.4), 0.35 * sin(t * 0.61 + e.lage.x * 0.4));
    let p = e.wind.y;
    let ast = e.wind.z * k * vec3<f32>(sin(t * 1.17 + p), 0.55 * sin(t * 1.43 + p * 1.7), 0.7 * sin(t * 0.97 + p * 2.3));
    var o = e.lage + vec3<f32>(neig.x, 0.0, neig.y) + ast;
    if (e.normale.w > 0.0) {
        let f = e.normale.w * 0.032 * (0.25 + k);
        let q = e.uv.x * 5.0 + p;
        o += f * vec3<f32>(sin(t * 5.3 + q), sin(t * 6.1 + q * 1.3), sin(t * 4.7 + q * 0.7));
    }
    return o;
}

@vertex
fn park_ecke(e: EckeA) -> ZwischenA {
    let p = park_bewegt(e);
    return ZwischenA(welt.ansicht * vec4<f32>(p, 1.0), p, e.normale.xyz, e.uv, e.ton.rgb * e.ton.rgb, e.licht, u32(e.ton.w * 255.0 + 0.5));
}

@vertex
fn park_sonnenschatten(e: EckeA) -> @builtin(position) vec4<f32> {
    if (u32(e.ton.w * 255.0 + 0.5) == M_BODEN) { return vec4<f32>(0.0, 0.0, -2.0, 1.0); }
    return welt.sonne_sicht * vec4<f32>(park_bewegt(e), 1.0);
}

@vertex
fn park_parkschatten(e: EckeA) -> @builtin(position) vec4<f32> {
    if (u32(e.ton.w * 255.0 + 0.5) == M_BODEN) { return vec4<f32>(0.0, 0.0, -2.0, 1.0); }
    return welt.park_sicht * vec4<f32>(park_bewegt(e), 1.0);
}

fn sonne_frei(p: vec3<f32>, pixel: vec2<f32>) -> f32 {
    let q = welt.park_sicht * vec4<f32>(p, 1.0);
    if (any(abs(q.xy) > vec2<f32>(0.99)) || q.z > 1.0 || q.z < 0.0) { return 1.0; }
    let uv = vec2<f32>(q.x * 0.5 + 0.5, 0.5 - q.y * 0.5);
    let w = pixelrauschen(pixel) * 6.2831853;
    let cs = vec2<f32>(cos(w), sin(w)) * 0.0022;
    var s = textureSampleCompareLevel(sonnenkarte, vergleich, uv + cs, q.z - 0.0012);
    s += textureSampleCompareLevel(sonnenkarte, vergleich, uv - cs, q.z - 0.0012);
    s += textureSampleCompareLevel(sonnenkarte, vergleich, uv + vec2<f32>(-cs.y, cs.x) * 0.5, q.z - 0.0012);
    s += textureSampleCompareLevel(sonnenkarte, vergleich, uv + vec2<f32>(cs.y, -cs.x) * 0.5, q.z - 0.0012);
    return s * 0.25;
}

fn weg_mitte(z: f32) -> f32 {
    return -2.6 - 1.9 * sin((z - 4.0) * 0.30);
}

@fragment
fn park_farbe(e: ZwischenA) -> @location(0) vec4<f32> {
    let zum_punkt = e.welt - welt.auge.xyz;
    let weit = length(zum_punkt);
    let blick = zum_punkt / weit;
    var n = normalize(e.normale);
    if (dot(n, blick) > 0.0) { n = -n; }
    let duv_x = dpdx(e.uv);
    let duv_y = dpdy(e.uv);
    var albedo = textureSampleGrad(farben, kachel, e.uv, i32(e.material), duv_x, duv_y).rgb * e.ton;
    let naesse = welt.licht_farbe.w;
    var glanz = 0.0;
    if (e.material == M_BODEN) {
        // Rasen, Laubstreu und Weg nach der Weltlage gemischt
        let p = e.welt.xz;
        let m = clamp(log2(weit * 0.35), 0.0, 5.0);
        let grob = rausch(p * 0.085, m).r;
        let mittel = rausch(p * 0.31 + 0.4, m).r;
        let fein = rausch(p * 0.9, m).g;
        let zellen = rausch(p * 0.62, m).b;
        let halm = rausch(vec2<f32>(p.x * 1.6, p.y * 0.55), m).g;
        var gras = mix(vec3<f32>(0.022, 0.027, 0.010), vec3<f32>(0.060, 0.058, 0.022), halm) * (0.6 + 0.8 * mittel);
        // welkes Laub: Zellen in Rost, Ocker und Braun, dichter in Mulden und unter Bäumen
        let art = wuerfel(floor(p * 15.0));
        var laub = mix(vec3<f32>(0.115, 0.040, 0.014), vec3<f32>(0.165, 0.090, 0.024), art);
        laub = mix(laub, vec3<f32>(0.060, 0.034, 0.020), rausch(p * 1.7, m).g) * (0.55 + 0.9 * (1.0 - zellen));
        let decke = smoothstep(0.44, 0.60, grob * 0.55 + mittel * 0.45 + (0.75 - e.licht.x) * 0.28);
        var c = mix(gras, laub, decke * 0.88);
        // Weg: feiner Kies mit Fahrspur, Laub am Rand
        let ab = abs(p.x - weg_mitte(p.y)) + (mittel - 0.5) * 0.5;
        let weg = 1.0 - smoothstep(0.62, 0.86, ab);
        let kies = mix(vec3<f32>(0.060, 0.052, 0.042), vec3<f32>(0.105, 0.092, 0.074), fein) * (0.75 + 0.5 * mittel);
        c = mix(c, mix(kies, laub, decke * 0.35 + 0.10), weg);
        let gx = rausch(p * 0.9 + vec2<f32>(0.006, 0.0), m).g - fein;
        let gz = rausch(p * 0.9 + vec2<f32>(0.0, 0.006), m).g - fein;
        n = normalize(n - vec3<f32>(gx, 0.0, gz) * 1.4);
        // Pfützen in den Spuren des Wegs, sobald es nass ist
        let pfuetze = weg * smoothstep(0.52, 0.60, rausch(p * 0.17 + 0.2, m).r) * smoothstep(0.25, 0.7, naesse);
        albedo = c * mix(1.0, 0.55, naesse);
        n = normalize(mix(n, vec3<f32>(0.0, 1.0, 0.0), pfuetze));
        glanz = max(pfuetze, 0.10 * naesse);
    } else if (e.material != M_LATERNENGLAS) {
        albedo *= mix(1.0, 0.68, naesse);
        glanz = 0.05 * naesse;
    }

    let laub = e.material == M_LAUB;
    // Himmel: von oben Zenit, seitlich Horizont; Laub lässt ihn durch
    let oben = select(n.y * 0.5 + 0.5, 0.7, laub);
    var licht = mix(welt.horizont.rgb * 0.55, welt.zenit.rgb * 0.55 + welt.horizont.rgb * 0.45, oben) * 1.9 * e.licht.x;
    licht += welt.glut.rgb * 0.35 * e.licht.x * (0.4 + 0.6 * max(dot(n, welt.sonne.xyz), 0.0));
    // Sonne bzw. Mond; Gegenlicht scheint durch die Blätter
    let nl = dot(n, welt.licht.xyz);
    let frei = sonne_frei(e.welt + n * 0.02, e.pos.xy);
    let direkt = welt.licht_farbe.rgb * frei;
    licht += direkt * max(nl, 0.0) * 0.9;
    if (laub) {
        let durch = max(-dot(n, welt.licht.xyz), 0.0) * 0.75 + 0.25 * pow(max(dot(blick, welt.licht.xyz), 0.0), 4.0);
        licht += direkt * durch * vec3<f32>(1.15, 0.85, 0.45);
    }
    licht += LATERNE * e.licht.y * welt.nacht.y * 1.15;
    // Licht aus dem Zimmer fällt aufs nächste Stück Rasen
    let zf = vec3<f32>(-1.2, 1.5, 1.2) - e.welt;
    let zd = dot(zf, zf);
    licht += welt.lampe_farbe.rgb * 0.05 * max(dot(n, zf * inverseSqrt(zd)), 0.0) / (zd + 1.0);
    var c = albedo * licht;
    if (glanz > 0.0) {
        let r = reflect(blick, n);
        let fres = 0.03 + 0.97 * pow(1.0 - max(dot(-blick, n), 0.0), 5.0);
        let spiegel = mix(welt.horizont.rgb, welt.zenit.rgb, clamp(r.y * 1.6, 0.0, 1.0)) + welt.glut.rgb * pow(max(dot(r, welt.sonne.xyz), 0.0), 12.0);
        var s = spiegel * e.licht.x;
        for (var i = 0; i < 3; i++) {
            let zl = welt.laternen[i].xyz - e.welt;
            let l2 = dot(zl, zl);
            s += LATERNE * welt.nacht.y * 2.2 * pow(max(dot(r, zl * inverseSqrt(l2)), 0.0), 90.0) / (1.0 + 0.05 * l2);
        }
        c += s * fres * glanz * 1.6;
    }
    if (e.material == M_LATERNENGLAS) {
        // Mattglas: Glut in der Mitte, zum Rand schwächer; am Tag spiegelt es den Himmel
        let kern = 0.55 + 0.45 * pow(abs(dot(n, blick)), 1.5);
        c = mix(welt.horizont.rgb * 0.5, vec3<f32>(1.0, 0.64, 0.30) * 0.85 * kern, welt.nacht.y);
    }
    let nah = clamp(1.0 - (e.welt.y + 0.6) * 0.8, 0.0, 1.0) * (0.35 + 0.95 * rausch(e.welt.xz * 0.045 + vec2<f32>(welt.auge.w * 0.0035 * welt.leben.x, 0.0), 2.0).r);
    return vec4<f32>(mit_dunst(c, blick, weit, nah * (0.4 + welt.dunst.w)), weit);
}

// ---------------------------------------------------------------- fallendes Laub

struct FallAus {
    @builtin(position) pos: vec4<f32>,
    @location(0) welt: vec3<f32>,
    @location(1) normale: vec3<f32>,
    @location(2) @interpolate(flat) farbe: vec3<f32>,
};

@vertex
fn fall_ecke(@builtin(vertex_index) i: u32, @builtin(instance_index) nr: u32) -> FallAus {
    let k = f32(nr);
    let t = welt.auge.w * welt.leben.x;
    // Umlauf je Blatt: fällt in 9 … 17 s, dann von vorn an anderer Stelle
    let dauer = 9.0 + 8.0 * wuerfel1(k + 1.0);
    let lauf = t / dauer + wuerfel1(k + 2.0);
    let runde = floor(lauf);
    let s = lauf - runde;
    let saat = k * 7.13 + runde * 3.71;
    let z = 2.4 + 11.0 * wuerfel1(saat + 0.3);
    let x0 = -0.36 * z + (wuerfel1(saat + 1.1) * 2.0 - 1.0) * (1.4 + 0.24 * z);
    let wind = welt.leben.y * 2.0;
    let schaukel = s * (7.0 + 5.0 * wuerfel1(saat + 2.0)) + k;
    let p = vec3<f32>(
        x0 + s * (0.7 + 1.1 * wind) + 0.28 * sin(schaukel),
        4.6 - 5.6 * s + 0.12 * cos(schaukel * 2.0),
        z + 0.22 * cos(schaukel * 0.8));
    let g = 0.036 + 0.028 * wuerfel1(saat + 4.0);
    let a = vec2<f32>(schaukel * 1.3, schaukel * 0.9 + k);
    let e1 = normalize(vec3<f32>(cos(a.x), 0.5 * sin(a.y), sin(a.x)));
    let e2 = normalize(cross(e1, normalize(vec3<f32>(0.3 * sin(a.y), 1.0, 0.4 * cos(a.y)))));
    var q = array<vec2<f32>, 6>(vec2<f32>(-1.0, 0.0), vec2<f32>(0.1, 0.62), vec2<f32>(1.0, 0.0), vec2<f32>(-1.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(0.1, -0.62));
    let c = q[i % 6u];
    let ort = p + (e1 * c.x + e2 * c.y) * g;
    // ohne Leben oder Wind liegt alles still: dann fällt nichts
    let da = step(0.02, welt.leben.x) * step(k, 26.0 + 64.0 * welt.leben.y);
    let ton = wuerfel1(saat + 5.0);
    let farbe = mix(vec3<f32>(0.30, 0.095, 0.022), vec3<f32>(0.42, 0.24, 0.045), ton);
    return FallAus(select(vec4<f32>(0.0, 0.0, -2.0, 1.0), welt.ansicht * vec4<f32>(ort, 1.0), da > 0.5), ort, normalize(cross(e1, e2)), farbe);
}

@fragment
fn fall_farbe(e: FallAus) -> @location(0) vec4<f32> {
    let zum = e.welt - welt.auge.xyz;
    let weit = length(zum);
    let blick = zum / weit;
    var licht = (welt.horizont.rgb * 0.8 + welt.zenit.rgb * 0.5);
    licht += welt.licht_farbe.rgb * (0.3 + 0.7 * abs(dot(e.normale, welt.licht.xyz))) * sonne_frei(e.welt, e.pos.xy);
    for (var i = 0; i < 3; i++) {
        let l = welt.laternen[i].xyz - e.welt;
        licht += LATERNE * welt.nacht.y * 0.9 / (dot(l, l) + 0.3);
    }
    return vec4<f32>(mit_dunst(e.farbe * licht, blick, weit, 0.0), weit);
}

// ---------------------------------------------------------------- Regen

struct RegenAus {
    @builtin(position) pos: vec4<f32>,
    @location(0) q: vec2<f32>,
    @location(1) @interpolate(flat) hell: vec3<f32>,
};

@vertex
fn regen_ecke(@builtin(vertex_index) i: u32, @builtin(instance_index) nr: u32) -> RegenAus {
    let k = f32(nr);
    let t = welt.auge.w * max(welt.leben.x, 0.02);
    let tempo = 7.0 + 2.5 * wuerfel1(k + 0.2);
    let hoehe = 6.0;
    let lauf = t * tempo / hoehe + wuerfel1(k + 0.7);
    let runde = floor(lauf);
    let s = lauf - runde;
    let saat = k * 3.17 + runde * 1.93;
    // dicht vor dem Fenster mehr, nach hinten weniger
    let z = 1.45 + 9.0 * pow(wuerfel1(saat + 1.0), 1.6);
    let x = -0.34 * z + (wuerfel1(saat + 2.0) * 2.0 - 1.0) * (1.3 + 0.22 * z);
    let schraeg = 0.10 + 0.22 * welt.leben.y;
    let p = vec3<f32>(x + s * hoehe * schraeg, 4.4 - s * hoehe, z);
    let lang = 0.13 + 0.10 * wuerfel1(k + 3.0);
    let breit = 0.0011 + 0.00055 * z;
    var q = array<vec2<f32>, 6>(vec2<f32>(-1.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 0.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0));
    let c = q[i % 6u];
    let ort = p + welt.rechts.xyz * c.x * breit + vec3<f32>(schraeg, -1.0, 0.0) * c.y * lang;
    var hell = welt.horizont.rgb * 0.55 + welt.zenit.rgb * 0.3 + vec3<f32>(0.0015, 0.0017, 0.002);
    for (var j = 0; j < 3; j++) {
        let l = welt.laternen[j].xyz - p;
        hell += LATERNE * welt.nacht.y * 0.35 / (dot(l, l) + 0.4);
    }
    let da = welt.fenster.w * 1600.0 > k;
    return RegenAus(select(vec4<f32>(0.0, 0.0, -2.0, 1.0), welt.ansicht * vec4<f32>(ort, 1.0), da), c, hell);
}

@fragment
fn regen_farbe(e: RegenAus) -> @location(0) vec4<f32> {
    let a = (1.0 - e.q.x * e.q.x) * smoothstep(0.0, 0.25, e.q.y) * (1.0 - smoothstep(0.75, 1.0, e.q.y)) * 0.42;
    return vec4<f32>(e.hell * a, 0.0);
}

// ---------------------------------------------------------------- Kerze in der Scheibe

// Das Fensterglas spiegelt die Kerze: dieselbe Flamme, an der Scheibe gespiegelt und schwach.
struct FlammeAus { @builtin(position) pos: vec4<f32>, @location(0) q: vec2<f32> };

@vertex
fn spiegelkerze_ecke(@builtin(vertex_index) i: u32) -> FlammeAus {
    var q = array<vec2<f32>, 6>(vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0));
    let c = q[i % 6u];
    var p = welt.kerze.xyz;
    p.z = 2.0 * SCHEIBE_Z - p.z;
    let ort = p + welt.rechts.xyz * c.x * 0.05 + vec3<f32>(0.0, 1.0, 0.0) * (c.y * 0.05 + 0.012);
    return FlammeAus(select(vec4<f32>(0.0, 0.0, -2.0, 1.0), welt.ansicht * vec4<f32>(ort, 1.0), welt.kerze.w > 0.0), c);
}

@fragment
fn spiegelkerze_farbe(e: FlammeAus) -> @location(0) vec4<f32> {
    let q = vec2<f32>(e.q.x, e.q.y + 0.1);
    let kern = exp(-dot(q * vec2<f32>(9.0, 3.6), q * vec2<f32>(9.0, 3.6)));
    let hof = exp(-dot(q, q) * 7.0) * 0.05;
    return vec4<f32>(vec3<f32>(1.0, 0.55, 0.20) * (kern * 0.35 + hof) * welt.kerze.w * (0.25 + 0.75 * welt.regler.w), 0.0);
}

// ---------------------------------------------------------------- verkleinerte Stufen

@group(0) @binding(6) var quelle: texture_2d<f32>;
@group(0) @binding(7) var weich: sampler;

@fragment
fn mip_farbe(e: VollAus) -> @location(0) vec4<f32> {
    let t = 1.0 / vec2<f32>(textureDimensions(quelle));
    // neun Abtastungen: weiches Verkleinern ohne Kästchen
    var s = textureSampleLevel(quelle, weich, e.uv, 0.0) * 0.25;
    s += textureSampleLevel(quelle, weich, e.uv + vec2<f32>(t.x, t.y), 0.0) * 0.125;
    s += textureSampleLevel(quelle, weich, e.uv + vec2<f32>(-t.x, t.y), 0.0) * 0.125;
    s += textureSampleLevel(quelle, weich, e.uv + vec2<f32>(t.x, -t.y), 0.0) * 0.125;
    s += textureSampleLevel(quelle, weich, e.uv + vec2<f32>(-t.x, -t.y), 0.0) * 0.125;
    s += textureSampleLevel(quelle, weich, e.uv + vec2<f32>(2.0 * t.x, 0.0), 0.0) * 0.0625;
    s += textureSampleLevel(quelle, weich, e.uv + vec2<f32>(-2.0 * t.x, 0.0), 0.0) * 0.0625;
    s += textureSampleLevel(quelle, weich, e.uv + vec2<f32>(0.0, 2.0 * t.y), 0.0) * 0.0625;
    s += textureSampleLevel(quelle, weich, e.uv + vec2<f32>(0.0, -2.0 * t.y), 0.0) * 0.0625;
    return s;
}

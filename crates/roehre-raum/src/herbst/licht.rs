//! Vorberechnetes Licht der Szene `herbst`.
//!
//! Das Zimmer steht still, nur die Lichter ändern sich. Licht ist linear: es genügt, einmal zu
//! rechnen, wie viel von **jeder** Lichtquelle bei jeder Ecke ankommt, auch über Wände, Boden
//! und Decke zurückgeworfen. Der Shader multipliziert das je Bild mit der augenblicklichen Farbe
//! von Lampe, Himmel, Bildschirm und Kerze. So bekommt der Raum weiches, farbiges Streulicht
//! (der rote Vorhang färbt die Wand daneben), das je Bild fast nichts kostet.
//!
//! Gerechnet wird auf der CPU mit Strahlen durch einen Hüllkörperbaum, im Hintergrund
//! (`Raum` zeichnet bis dahin mit einer Näherung).

use super::draussen::{self, EckeA, NetzA};
use crate::geometrie::{add, cross, dot, mul, norm, sub, Netz, V3};
use crate::texturen::Material;

/// Licht je Ecke des Zimmers: (Lampe rgb, Verdeckung), (Fenster rgb, Kerze), (Bild rgb, frei).
pub type Licht = [[f32; 4]; 3];

struct Knoten {
    min: V3,
    max: V3,
    /// Blatt: erstes Dreieck; sonst linkes Kind (das rechte folgt darauf)
    erst: u32,
    /// > 0: Zahl der Dreiecke im Blatt
    zahl: u32,
}

struct Dreieck {
    a: V3,
    e1: V3,
    e2: V3,
    nr: u32,
}

/// Hüllkörperbaum über Dreiecke.
pub struct Baum {
    knoten: Vec<Knoten>,
    dreiecke: Vec<Dreieck>,
}

pub struct Treffer {
    pub t: f32,
    pub dreieck: u32,
}

impl Baum {
    pub fn neu(dreiecke: impl Iterator<Item = (u32, [V3; 3])>) -> Self {
        let mut d: Vec<(V3, Dreieck)> = dreiecke
            .map(|(nr, [a, b, c])| (mul(add(add(a, b), c), 1.0 / 3.0), Dreieck { a, e1: sub(b, a), e2: sub(c, a), nr }))
            .collect();
        let mut knoten = vec![Knoten { min: [0.0; 3], max: [0.0; 3], erst: 0, zahl: 0 }];
        let mut stapel = vec![(0usize, 0usize, d.len())];
        while let Some((k, von, bis)) = stapel.pop() {
            let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
            let (mut clo, mut chi) = (lo, hi);
            for (m, t) in &d[von..bis] {
                for p in [t.a, add(t.a, t.e1), add(t.a, t.e2)] {
                    for x in 0..3 {
                        lo[x] = lo[x].min(p[x]);
                        hi[x] = hi[x].max(p[x]);
                    }
                }
                for x in 0..3 {
                    clo[x] = clo[x].min(m[x]);
                    chi[x] = chi[x].max(m[x]);
                }
            }
            knoten[k].min = lo;
            knoten[k].max = hi;
            let achse = (0..3).max_by(|&a, &b| (chi[a] - clo[a]).total_cmp(&(chi[b] - clo[b]))).expect("drei Achsen");
            if bis - von <= 4 || chi[achse] - clo[achse] < 1e-6 {
                knoten[k].erst = von as u32;
                knoten[k].zahl = (bis - von) as u32;
                continue;
            }
            let mitte = (von + bis) / 2;
            d[von..bis].select_nth_unstable_by(mitte - von, |a, b| a.0[achse].total_cmp(&b.0[achse]));
            let links = knoten.len();
            knoten.push(Knoten { min: lo, max: hi, erst: 0, zahl: 0 });
            knoten.push(Knoten { min: lo, max: hi, erst: 0, zahl: 0 });
            knoten[k].erst = links as u32;
            stapel.push((links, von, mitte));
            stapel.push((links + 1, mitte, bis));
        }
        Self { knoten, dreiecke: d.into_iter().map(|x| x.1).collect() }
    }

    /// Nächster Treffer auf dem Strahl bis `tmax`; mit `irgendeiner` genügt der erstbeste.
    pub fn strahl(&self, o: V3, d: V3, tmax: f32, irgendeiner: bool) -> Option<Treffer> {
        if self.dreiecke.is_empty() {
            return None;
        }
        let inv = d.map(|x| 1.0 / if x.abs() < 1e-9 { 1e-9f32.copysign(x) } else { x });
        let huelle = |k: &Knoten, t: f32| -> f32 {
            let (mut nah, mut fern) = (0.0f32, t);
            for x in 0..3 {
                let (a, b) = ((k.min[x] - o[x]) * inv[x], (k.max[x] - o[x]) * inv[x]);
                nah = nah.max(a.min(b));
                fern = fern.min(a.max(b));
            }
            if nah <= fern { nah } else { f32::MAX }
        };
        let mut best = tmax;
        let mut treffer = None;
        let mut stapel = [0u32; 48];
        let mut sp = 1;
        while sp > 0 {
            sp -= 1;
            let k = &self.knoten[stapel[sp] as usize];
            if huelle(k, best) == f32::MAX {
                continue;
            }
            if k.zahl > 0 {
                for t in &self.dreiecke[k.erst as usize..(k.erst + k.zahl) as usize] {
                    let p = cross(d, t.e2);
                    let det = dot(t.e1, p);
                    if det.abs() < 1e-12 {
                        continue;
                    }
                    let f = 1.0 / det;
                    let s = sub(o, t.a);
                    let u = f * dot(s, p);
                    if !(0.0..=1.0).contains(&u) {
                        continue;
                    }
                    let q = cross(s, t.e1);
                    let v = f * dot(d, q);
                    if v < 0.0 || u + v > 1.0 {
                        continue;
                    }
                    let w = f * dot(t.e2, q);
                    if w > 1e-4 && w < best {
                        best = w;
                        treffer = Some(Treffer { t: w, dreieck: t.nr });
                        if irgendeiner {
                            return treffer;
                        }
                    }
                }
            } else {
                let (l, r) = (k.erst, k.erst + 1);
                let (tl, tr) = (huelle(&self.knoten[l as usize], best), huelle(&self.knoten[r as usize], best));
                // das nähere Kind zuletzt auf den Stapel: es kommt zuerst dran
                let (nah, fern, tn, tf) = if tl <= tr { (l, r, tl, tr) } else { (r, l, tr, tl) };
                if tf < f32::MAX {
                    stapel[sp] = fern;
                    sp += 1;
                }
                if tn < f32::MAX {
                    stapel[sp] = nah;
                    sp += 1;
                }
            }
        }
        treffer
    }

    pub fn frei(&self, o: V3, ziel: V3, rest: f32) -> bool {
        let d = sub(ziel, o);
        let l = dot(d, d).sqrt();
        l <= rest || self.strahl(o, mul(d, 1.0 / l), l - rest, true).is_none()
    }
}

/// Rechnet `f` für 0 … n auf allen Kernen (zwei bleiben für das Spiel frei).
fn parallel<T: Send + Clone + Default>(n: usize, f: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let kerne = std::thread::available_parallelism().map_or(4, |k| k.get()).saturating_sub(2).max(1);
    let mut aus = vec![T::default(); n];
    let stueck = 512;
    let zaehler = std::sync::atomic::AtomicUsize::new(0);
    let teile: Vec<std::sync::Mutex<&mut [T]>> = aus.chunks_mut(stueck).map(std::sync::Mutex::new).collect();
    std::thread::scope(|s| {
        for _ in 0..kerne.min(teile.len().max(1)) {
            s.spawn(|| {
                crate::gpu::nachrangig();
                loop {
                    let i = zaehler.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(teil) = teile.get(i) else { break };
                    for (k, z) in teil.lock().expect("nur ein Faden je Stück").iter_mut().enumerate() {
                        *z = f(i * stueck + k);
                    }
                }
            });
        }
    });
    drop(teile);
    aus
}

fn streu(i: usize, k: u32) -> f32 {
    let mut h = (i as u32).wrapping_mul(0x9E37_79B1) ^ k.wrapping_mul(0x85EB_CA77);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    (h >> 8) as f32 / 16_777_216.0
}

/// Kosinusgewichtete Richtung Nr. `j` um die Normale `n`, je Ecke anders gedreht.
fn halbkugel(n: V3, j: usize, zahl: usize, ecke: usize) -> V3 {
    let (d1, d2) = (streu(ecke, 1), streu(ecke, 2));
    let u = ((j as f32 + 0.5) / zahl as f32 + d1).fract();
    let v = (j as f32 * 0.618_034 + d2).fract();
    let (r, w) = (u.sqrt(), v * std::f32::consts::TAU);
    let quer = norm(cross(n, if n[1].abs() < 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] }));
    let hoch = cross(quer, n);
    norm(add(add(mul(quer, r * w.cos()), mul(hoch, r * w.sin())), mul(n, (1.0 - u).max(0.0).sqrt())))
}

/// Lage und Größe der Lichtquellen im Zimmer.
#[derive(Clone, Copy)]
pub struct Quellen {
    pub lampe: V3,
    /// Fensteröffnung: x0, x1, y0, y1, z
    pub fenster: [f32; 5],
    pub bild: V3,
    pub bild_halb: [f32; 2],
    pub kerze: V3,
}

/// Wie viel Licht der Schirm in Richtung `l` (vom Punkt zur Birne) durchlässt – dieselbe Formel
/// wie `schirm` im Shader: durch die Öffnungen oben und unten ungehindert, sonst gedämpft durch
/// den Stoff.
pub fn schirm(l: V3) -> f32 {
    let glatt = |a: f32, b: f32, x: f32| {
        let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    // l.y > 0: der Punkt liegt unter der Birne
    0.13 + 0.87 * glatt(0.50, 0.60, l[1]).max(glatt(0.76, 0.84, -l[1]))
}

/// Rechnet das Licht für jede Ecke des Zimmers. `farben` ist die mittlere Farbe je Material.
pub fn zimmer(netz: &Netz, farben: &[V3], q: &Quellen, strahlen: usize) -> Vec<Licht> {
    let ohne = [Material::Bildroehre as u32, Material::Scheibe as u32, Material::LedRot as u32, Material::Gluehbirne as u32, Material::Beschriftung as u32, Material::Skala as u32, Material::Kanalskala as u32];
    let baum = Baum::neu(netz.indizes.chunks(3).enumerate().filter_map(|(i, d)| {
        let m = netz.ecken[d[0] as usize].material;
        (!ohne.contains(&m)).then(|| (i as u32, [d[0], d[1], d[2]].map(|k| netz.ecken[k as usize].lage)))
    }));
    let n = netz.ecken.len();
    // Betrachterseite zählt: Flächen sind zweiseitig, die Normale der Ecke gilt
    let [fx0, fx1, fy0, fy1, fz] = q.fenster;
    let fensterflaeche = (fx1 - fx0) * (fy1 - fy0);
    // 1. direktes Licht: Lampe, Fenster, Bild, Kerze
    let direkt: Vec<[f32; 4]> = parallel(n, |i| {
        let e = &netz.ecken[i];
        let o = add(e.lage, mul(e.normale, 2e-3));
        let zl = sub(q.lampe, o);
        let dd = dot(zl, zl);
        let l = mul(zl, 1.0 / dd.sqrt());
        let cos = dot(e.normale, l);
        let mut lampe = 0.0;
        if cos > 0.0 {
            // die Birne sitzt im Schirm: die letzten 27 cm gehören zur Lampe selbst
            let frei = (0..4).filter(|&k| {
                let v = [streu(i, 10 + k) - 0.5, streu(i, 20 + k) - 0.5, streu(i, 30 + k) - 0.5];
                baum.frei(o, add(q.lampe, mul(v, 0.10)), 0.27)
            }).count() as f32 / 4.0;
            lampe = cos * schirm(l) / (dd + 0.04) * frei;
        }
        let mut fenster = 0.0;
        if o[2] < fz {
            for k in 0..32usize {
                let s = ((k % 8) as f32 + streu(i, 40 + k as u32)) / 8.0;
                let t = ((k / 8) as f32 + streu(i, 80 + k as u32)) / 4.0;
                let p = [fx0 + (fx1 - fx0) * s, fy0 + (fy1 - fy0) * t, fz];
                let z = sub(p, o);
                let zz = dot(z, z).max(1e-4);
                let r = mul(z, 1.0 / zz.sqrt());
                let c = dot(e.normale, r) * r[2];
                if c > 0.0 && dot(e.normale, r) > 0.0 && baum.frei(o, p, 0.004) {
                    fenster += c / (std::f32::consts::PI * (zz + 0.02));
                }
            }
            fenster *= fensterflaeche / 32.0;
        }
        let mut bild = 0.0;
        if o[2] < q.bild[2] - 0.004 {
            for k in 0..6usize {
                let p = [q.bild[0] + q.bild_halb[0] * (((k % 3) as f32 + streu(i, 120 + k as u32)) / 1.5 - 1.0), q.bild[1] + q.bild_halb[1] * ((k / 3) as f32 + streu(i, 130 + k as u32) - 1.0), q.bild[2] - 0.012];
                let z = sub(p, o);
                let zz = dot(z, z).max(1e-4);
                let r = mul(z, 1.0 / zz.sqrt());
                let (c, v) = (dot(e.normale, r), r[2]);
                if c > 0.0 && v > 0.0 && baum.frei(o, p, 0.004) {
                    bild += c * v / (std::f32::consts::PI * (zz + 0.01));
                }
            }
            bild *= 4.0 * q.bild_halb[0] * q.bild_halb[1] / 6.0;
        }
        let zk = sub(q.kerze, o);
        let dk = dot(zk, zk);
        let ck = dot(e.normale, zk) / dk.sqrt().max(1e-4);
        let kerze = if ck > 0.0 && dk < 9.0 && baum.frei(o, q.kerze, 0.03) { ck / (dk + 0.004) } else { 0.0 };
        [lampe, fenster.min(1.0), bild.min(1.0), kerze.min(40.0)]
    });
    // 2. Strahlen in die Halbkugel: wen sieht jede Ecke?
    type Sicht = (Vec<u32>, f32);
    let sicht: Vec<Sicht> = parallel(n, |i| {
        let e = &netz.ecken[i];
        let o = add(e.lage, mul(e.normale, 2e-3));
        let mut nah = 0.0;
        let mut v = Vec::with_capacity(strahlen);
        for j in 0..strahlen {
            let d = halbkugel(e.normale, j, strahlen, i);
            match baum.strahl(o, d, 12.0, false) {
                Some(t) => {
                    v.push(t.dreieck);
                    nah += (1.0 - t.t / 0.35).max(0.0).powf(1.2);
                }
                None => v.push(u32::MAX),
            }
        }
        (v, 1.0 - nah / strahlen as f32)
    });
    // 3. drei Rückwürfe: gesammelt wird, was die gesehenen Flächen selbst bekommen
    let farbe = |m: u32| farben.get(m as usize).copied().unwrap_or([0.2; 3]);
    let mut indirekt: Vec<[[f32; 3]; 4]> = vec![[[0.0; 3]; 4]; n];
    for _ in 0..3 {
        let je_dreieck: Vec<[[f32; 3]; 4]> = netz
            .indizes
            .chunks(3)
            .map(|d| {
                let alb = farbe(netz.ecken[d[0] as usize].material);
                let mut s = [[0.0f32; 3]; 4];
                for &k in d {
                    for (q, zeile) in s.iter_mut().enumerate() {
                        for c in 0..3 {
                            zeile[c] += alb[c] * (direkt[k as usize][q] + indirekt[k as usize][q][c]) / 3.0;
                        }
                    }
                }
                s
            })
            .collect();
        indirekt = parallel(n, |i| {
            let mut s = [[0.0f32; 3]; 4];
            for &d in &sicht[i].0 {
                if d != u32::MAX {
                    for (q, zeile) in s.iter_mut().enumerate() {
                        for c in 0..3 {
                            zeile[c] += je_dreieck[d as usize][q][c];
                        }
                    }
                }
            }
            s.map(|z| z.map(|x| x / strahlen as f32))
        });
    }
    let mut aus: Vec<Licht> = (0..n)
        .map(|i| {
            let (d, t) = (direkt[i], indirekt[i]);
            [
                [t[0][0], t[0][1], t[0][2], sicht[i].1],
                [d[1] + t[1][0], d[1] + t[1][1], d[1] + t[1][2], d[3] + (t[3][0] + t[3][1] + t[3][2]) / 3.0],
                [t[2][0], t[2][1], t[2][2], 0.0],
            ]
        })
        .collect();
    glaetten(&mut aus, &netz.indizes, 3);
    aus
}

/// Mittelt jede Ecke mit ihren Nachbarn im Netz: nimmt dem Ergebnis das Rauschen der Strahlen.
fn glaetten(l: &mut Vec<Licht>, indizes: &[u32], runden: usize) {
    for _ in 0..runden {
        let mut summe = vec![([[0.0f32; 4]; 3], 0.0f32); l.len()];
        for d in indizes.chunks(3) {
            for (a, b) in [(d[0], d[1]), (d[1], d[2]), (d[2], d[0]), (d[1], d[0]), (d[2], d[1]), (d[0], d[2])] {
                let von = l[b as usize];
                let (s, g) = &mut summe[a as usize];
                for q in 0..3 {
                    for c in 0..4 {
                        s[q][c] += von[q][c];
                    }
                }
                *g += 1.0;
            }
        }
        for (z, (s, g)) in l.iter_mut().zip(summe) {
            if g > 0.0 {
                for q in 0..3 {
                    for c in 0..4 {
                        z[q][c] = 0.4 * z[q][c] + 0.6 * s[q][c] / g;
                    }
                }
            }
        }
    }
}

/// Licht der Außenwelt: wie viel Himmel jede Ecke sieht und was von den Laternen ankommt,
/// jeweils mit den Schatten von Stämmen und Kronen. Vier Ecken eines Blatts teilen sich ein
/// Ergebnis.
pub fn aussen(netz: &NetzA) -> Vec<[f32; 2]> {
    let baum = Baum::neu(netz.indizes.chunks(3).enumerate().filter(|(_, d)| draussen::wirft_schatten(netz.ecken[d[0] as usize].material)).map(|(i, d)| (i as u32, [d[0], d[1], d[2]].map(|k| netz.ecken[k as usize].lage))));
    let lampen = draussen::laternen().map(|f| [f[0], f[1] + draussen::LATERNE_LICHT, f[2]]);
    let laub = Material::Laub as u32;
    // Blätter: nur die erste der vier Ecken rechnen
    let mut gruppe: Vec<u32> = (0..netz.ecken.len() as u32).collect();
    for d in netz.indizes.chunks(3) {
        if netz.ecken[d[0] as usize].material == laub {
            for &k in &d[1..] {
                gruppe[k as usize] = d[0];
            }
        }
    }
    let werte: Vec<[f32; 2]> = parallel(netz.ecken.len(), |i| {
        if gruppe[i] != i as u32 {
            return [0.0; 2];
        }
        let e: &EckeA = &netz.ecken[i];
        let blatt = e.material == laub;
        let o = add(e.lage, mul(e.normale, 0.01));
        let zahl = 20;
        let mut himmel = 0.0;
        for j in 0..zahl {
            let auf = if blatt { [0.0, 1.0, 0.0] } else { norm(add(e.normale, [0.0, 0.6, 0.0])) };
            let d = halbkugel(auf, j, zahl, i);
            if d[1] > 0.0 && baum.strahl(o, d, 9.0, true).is_none() {
                himmel += 1.0;
            }
        }
        let mut laterne = 0.0;
        for l in lampen {
            let z = sub(l, o);
            let dd = dot(z, z);
            if dd > 170.0 {
                continue;
            }
            let r = mul(z, 1.0 / dd.sqrt());
            let c = if blatt { 0.35 + 0.35 * dot(e.normale, r).abs() } else { dot(e.normale, r).max(0.0) };
            // die Haube hält das Licht nach oben ab
            let kegel = ((r[1] + 0.35) / 0.5).clamp(0.08, 1.0);
            if c > 0.0 && baum.frei(o, l, 0.22) {
                laterne += c * kegel / (dd + 0.3);
            }
        }
        [himmel / zahl as f32, laterne]
    });
    (0..netz.ecken.len()).map(|i| werte[gruppe[i] as usize]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometrie::Trafo;

    #[test]
    fn baum_findet_dasselbe_wie_stumpfes_suchen() {
        let mut n = Netz::default();
        n.quader(&Trafo::bei([0.3, 0.2, 1.0]).nach(&Trafo::dreh_y(0.4)), [0.4, 0.3, 0.2], 0.05, Material::Lack, 1.0);
        n.drehkoerper(&Trafo::bei([-0.6, 0.0, 1.4]), &[(0.0, 0.0), (0.3, 0.1), (0.2, 0.6), (0.0, 0.7)], 24, Material::Lack, 1.0);
        let dreiecke: Vec<(u32, [V3; 3])> = n.indizes.chunks(3).enumerate().map(|(i, d)| (i as u32, [d[0], d[1], d[2]].map(|k| n.ecken[k as usize].lage))).collect();
        let b = Baum::neu(dreiecke.iter().copied());
        let mut treffer = 0;
        for i in 0..600 {
            let d = norm([streu(i, 1) * 1.2 - 0.6, streu(i, 2) * 0.6 - 0.25, 1.0]);
            let o = [0.0, 0.2, -1.0];
            let stumpf = dreiecke.iter().filter_map(|t| Baum::neu(std::iter::once(*t)).strahl(o, d, 9.0, false).map(|x| x.t)).fold(f32::MAX, f32::min);
            match b.strahl(o, d, 9.0, false) {
                Some(t) => {
                    treffer += 1;
                    assert!((t.t - stumpf).abs() < 1e-4);
                }
                None => assert_eq!(stumpf, f32::MAX),
            }
        }
        assert!(treffer > 100);
    }

    #[test]
    fn geschlossener_weisser_kasten_wird_gleichmaessig_hell() {
        // Lampe in einem Kasten mit Rückwurf 0,5: indirekt kommt etwa so viel wie direkt dazu
        let mut n = Netz::default();
        let mut innen = Netz::default();
        innen.quader(&Trafo::EINS, [1.0, 1.0, 1.0], 0.0, Material::Tapete, 1.0);
        for e in &mut innen.ecken {
            e.normale = mul(e.normale, -1.0);
        }
        n.ecken = innen.ecken;
        n.indizes = innen.indizes;
        n.verfeinern(|_| 0.4, |_| false);
        let farben = vec![[0.5; 3]; 80];
        let q = Quellen { lampe: [0.0; 3], fenster: [9.0, 9.1, 9.0, 9.1, -9.0], bild: [0.0, 0.0, -9.0], bild_halb: [0.1, 0.1], kerze: [0.0, 99.0, 0.0] };
        let l = zimmer(&n, &farben, &q, 64);
        let mittel: f32 = l.iter().map(|x| x[0][0]).sum::<f32>() / l.len() as f32;
        assert!(mittel > 0.1 && mittel < 1.5, "{mittel}");
        assert!(l.iter().all(|x| x.iter().flatten().all(|v| v.is_finite() && *v >= 0.0)));
    }
}

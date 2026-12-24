//! Die klassische Szene: das Wohnzimmer bei Nacht im Stil der späten PS2-Zeit (Stand
//! November 2026), unverändert wählbar über `raum.szene = "klassisch"`.
//!
//! Shader: `shader/eigen/raum/raum3d.wgsl`. Neue Arbeit gehört in die Szene `herbst`.

use roehre_wgpu::{FlaechenZiel, MaterialWerte};

use crate::gpu::*;
use crate::{blick, geometrie, mal, perspektive, szene, texturen, Ansicht, Mat};

const SCHATTEN: u32 = 2048;

/// Größe des Szenen-Uniforms: 240 Byte Grundwerte, dazu `PARK_VEC4` Vektoren für Licht und
/// Schattenwerfer des Parks (siehe `park_werte`).
const PARK_VEC4: usize = 56;
/// dazu die Matrix der Bildschirm-Schattenkarte (64 Byte)
const SZENE_BYTES: usize = 240 + PARK_VEC4 * 16 + 64;

/// Park im Uniform: Laternen 0–2 (xyz, Index ihrer Kulisse), Vektor 3 (Zahl der Kulissen,
/// Zahl der Kästen), danach je Kulisse drei Vektoren: (Mitte x, Fuß y, z, Breite), (Höhe, u0,
/// du, Texturebene), (v0, dv, 0, 0); danach je Schattenkasten der Bank zwei Vektoren:
/// (Mitte xyz, Drehung um y), (halbe Größe xyz, 0).
fn park_werte() -> Vec<f32> {
    let kulissen = szene::park_kulissen();
    let mut w = Vec::with_capacity(PARK_VEC4 * 4);
    for (i, l) in szene::laternenlicht().iter().enumerate() {
        w.extend([l[0], l[1], l[2], i as f32]);
    }
    let kaesten = szene::parkbank_kaesten();
    w.extend([kulissen.len() as f32, kaesten.len() as f32, 0.0, 0.0]);
    for k in &kulissen {
        w.extend([k.fuss[0], k.fuss[1], k.fuss[2], k.breite]);
        w.extend([k.hoehe, k.uv[0], k.uv[2], k.material as u32 as f32]);
        w.extend([k.uv[1], k.uv[3], 0.0, 0.0]);
    }
    let (fuss, drehung) = szene::parkbank();
    let t = geometrie::Trafo::bei(fuss).nach(&geometrie::Trafo::dreh_y(drehung));
    for (mitte, halb) in kaesten {
        let m = t.punkt(mitte);
        w.extend([m[0], m[1], m[2], drehung]);
        w.extend([halb[0], halb[1], halb[2], 0.0]);
    }
    assert!(w.len() <= PARK_VEC4 * 4, "zu viele Kulissen für das Uniform");
    w.resize(PARK_VEC4 * 4, 0.0);
    w
}

/// Sicht des Bildschirms für seine Schattenkarte: von der Glasmitte nach vorn (−z), 150°
/// weit, so dass alles auf dem Tisch davor erfasst ist.
fn bild_licht() -> Mat {
    let a = szene::BILD_MITTE;
    mal(&perspektive(150.0, 1.0, 0.02, 6.0), &blick(a, [a[0], a[1], a[2] - 1.0]))
}

struct Ziele {
    groesse: (u32, u32),
    farbe: wgpu::TextureView,
    aufgeloest: wgpu::TextureView,
    tiefe: wgpu::TextureView,
    /// helle Anteile auf 1/8 verkleinert (Glühen)
    glanz: wgpu::TextureView,
}

/// Der Raum.
pub struct Raum {
    /// Seitenverhältnis des Bildes, für das Fernseher, Tisch und Gegenstände gebaut sind
    bildformat: f32,
    /// Spielkonsole auf dem Tisch
    konsole: szene::Konsole,
    ecken: wgpu::Buffer,
    indizes: wgpu::Buffer,
    anzahl: u32,
    uniform: wgpu::Buffer,
    material_puffer: wgpu::Buffer,
    farben_textur: wgpu::Texture,
    farben: wgpu::TextureView,
    eigenschaften: wgpu::TextureView,
    kachel: wgpu::Sampler,
    rand: wgpu::Sampler,
    vergleich: wgpu::Sampler,
    schatten: wgpu::TextureView,
    /// Schattenkarte des Bildschirmlichts (Tasse, Fernbedienung, Kassetten vor dem Gerät)
    bildschatten: wgpu::TextureView,
    bildschatten_pipeline: wgpu::RenderPipeline,
    schatten_pipeline: wgpu::RenderPipeline,
    haupt_pipeline: wgpu::RenderPipeline,
    nach_pipeline: wgpu::RenderPipeline,
    glanz_pipeline: wgpu::RenderPipeline,
    glanz_layout: wgpu::BindGroupLayout,
    schatten_layout: wgpu::BindGroupLayout,
    haupt_layout: wgpu::BindGroupLayout,
    nach_layout: wgpu::BindGroupLayout,
    ziele: Option<Ziele>,
    srgb: bool,
}

/// Quelltext des Raum-Shaders samt Maskenfunktion (für eigene Backends übersetzbar).
pub fn shader_quelltext(shader_ordner: &std::path::Path) -> std::io::Result<String> {
    let maske = std::fs::read_to_string(shader_ordner.join("eigen/flaeche/roehre_maske.wgsl"))?;
    let raum = std::fs::read_to_string(shader_ordner.join("eigen/raum/raum3d.wgsl"))?;
    Ok(format!("{maske}\n{raum}"))
}

impl Raum {
    pub fn neu(device: &wgpu::Device, queue: &wgpu::Queue, shader_ordner: &std::path::Path, format: wgpu::TextureFormat) -> std::io::Result<Self> {
        Self::neu_fuer(device, queue, shader_ordner, format, szene::FORMAT_4_3)
    }

    /// Seitenverhältnis des Bildes, für das dieser Raum gebaut ist.
    pub fn bildformat(&self) -> f32 {
        self.bildformat
    }

    /// Der Raum mit einem Fernseher für ein Bild mit Seitenverhältnis `bildformat`
    /// (Breite/Höhe): 8:7 (SNES pixelgenau), 4:3, 16:9 oder dazwischen. Das Gerät behält seine
    /// Bauart (Holzmantel, Bediensäule), nur die Röhre und der Mantel sind breiter oder
    /// schmaler; der Tisch und die Gegenstände darauf passen sich an. Die Kamera bekommt
    /// dasselbe Format (`Kamera::bildformat`, `Ansicht::aus_einstellungen_fuer`).
    pub fn neu_fuer(device: &wgpu::Device, queue: &wgpu::Queue, shader_ordner: &std::path::Path, format: wgpu::TextureFormat, bildformat: f32) -> std::io::Result<Self> {
        Self::neu_mit(device, queue, shader_ordner, format, bildformat, szene::Konsole::Keine)
    }

    /// Die Konsole, mit der dieser Raum gebaut ist.
    pub fn konsole(&self) -> szene::Konsole {
        self.konsole
    }

    /// Wie `neu_fuer`, dazu eine Spielkonsole mit Controller auf dem Tisch (Option
    /// `raum.konsole`; nur Geräte, die es wirklich gab).
    pub fn neu_mit(device: &wgpu::Device, queue: &wgpu::Queue, shader_ordner: &std::path::Path, format: wgpu::TextureFormat, bildformat: f32, konsole: szene::Konsole) -> std::io::Result<Self> {
        let bildformat = bildformat.clamp(1.0, 2.4);
        // Materialien
        let ebenen = texturen::erzeugen_fuer(&texturen::ALLE[..texturen::ANZAHL_KLASSISCH as usize], texturen::GROESSE);
        let farben: Vec<Vec<u8>> = ebenen.iter().map(|e| e.0.clone()).collect();
        let eig: Vec<Vec<u8>> = ebenen.into_iter().map(|e| e.1).collect();
        let (farben_textur, farben) = texturfeld(device, queue, &farben, wgpu::TextureFormat::Rgba8UnormSrgb, true);
        let (_, eigenschaften) = texturfeld(device, queue, &eig, wgpu::TextureFormat::Rgba8Unorm, false);

        // Geometrie
        let netz = szene::bauen_mit(bildformat, konsole);
        let bytes = |d: &[u8], usage| {
            let b = device.create_buffer(&wgpu::BufferDescriptor { label: Some("roehre-raum"), size: d.len() as u64, usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
            queue.write_buffer(&b, 0, d);
            b
        };
        let ecken_bytes: Vec<u8> = netz
            .ecken
            .iter()
            .flat_map(|e| {
                let mut v = Vec::with_capacity(40);
                for f in e.lage.iter().chain(e.normale.iter()).chain(e.uv.iter()) {
                    v.extend_from_slice(&f.to_le_bytes());
                }
                v.extend_from_slice(&e.material.to_le_bytes());
                v.extend_from_slice(&e.wind.to_le_bytes());
                v
            })
            .collect();
        let index_bytes: Vec<u8> = netz.indizes.iter().flat_map(|i| i.to_le_bytes()).collect();
        let ecken = bytes(&ecken_bytes, wgpu::BufferUsages::VERTEX);
        let indizes = bytes(&index_bytes, wgpu::BufferUsages::INDEX);
        let uniform = bytes(&[0u8; SZENE_BYTES], wgpu::BufferUsages::UNIFORM);
        let material_puffer = bytes(&[0u8; 32], wgpu::BufferUsages::UNIFORM);

        // Abtaster
        let kachel = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("roehre-raum: Kachel"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 16,
            ..Default::default()
        });
        let rand = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("roehre-raum: Rand"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 16,
            ..Default::default()
        });
        let vergleich = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("roehre-raum: Schatten"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });
        let schatten = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("roehre-raum: Schattenkarte"),
                size: wgpu::Extent3d { width: SCHATTEN, height: SCHATTEN, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: TIEFE,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default());
        let bildschatten = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("roehre-raum: Schattenkarte des Bildschirms"),
                size: wgpu::Extent3d { width: SCHATTEN, height: SCHATTEN, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: TIEFE,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default());

        // Pipelines
        let modul = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("roehre-raum"),
            source: wgpu::ShaderSource::Wgsl(shader_quelltext(shader_ordner)?.into()),
        });
        let v = wgpu::ShaderStages::VERTEX;
        let f = wgpu::ShaderStages::FRAGMENT;
        let vf = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let schatten_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("roehre-raum: Schatten"), entries: &[eintrag(0, UNIFORM, v)] });
        let haupt_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("roehre-raum: Szene"),
            entries: &[
                eintrag(0, UNIFORM, vf),
                eintrag(1, UNIFORM, f),
                eintrag(2, textur(wgpu::TextureViewDimension::D2Array, true), f),
                eintrag(3, textur(wgpu::TextureViewDimension::D2Array, true), f),
                eintrag(4, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), f),
                eintrag(5, textur(wgpu::TextureViewDimension::D2, true), f),
                eintrag(6, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), f),
                eintrag(7, wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Depth, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }, f),
                eintrag(8, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison), f),
                eintrag(9, wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Depth, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }, f),
            ],
        });
        let nach_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("roehre-raum: Nachbearbeitung"),
            entries: &[
                eintrag(0, UNIFORM, f),
                eintrag(1, textur(wgpu::TextureViewDimension::D2, false), f),
                eintrag(2, textur(wgpu::TextureViewDimension::D2, true), f),
                eintrag(3, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), f),
            ],
        });
        let glanz_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("roehre-raum: Glanz"),
            entries: &[
                eintrag(0, UNIFORM, f),
                eintrag(1, textur(wgpu::TextureViewDimension::D2, true), f),
                eintrag(2, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), f),
            ],
        });
        let ecken_layout = wgpu::VertexBufferLayout {
            array_stride: 40,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Uint32, 4 => Float32],
        };
        let pl = |layout: &wgpu::BindGroupLayout| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("roehre-raum"), bind_group_layouts: &[Some(layout)], immediate_size: 0 })
        };
        let schatten_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("roehre-raum: Schatten"),
            layout: Some(&pl(&schatten_layout)),
            vertex: wgpu::VertexState { module: &modul, entry_point: Some("schatten_ecke"), compilation_options: Default::default(), buffers: &[Some(ecken_layout.clone())] },
            fragment: None,
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: TIEFE,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: Default::default(),
                bias: wgpu::DepthBiasState { constant: 2, slope_scale: 2.0, clamp: 0.0 },
            }),
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let bildschatten_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("roehre-raum: Bildschatten"),
            layout: Some(&pl(&schatten_layout)),
            vertex: wgpu::VertexState { module: &modul, entry_point: Some("bildschatten_ecke"), compilation_options: Default::default(), buffers: &[Some(ecken_layout.clone())] },
            fragment: None,
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: TIEFE,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: Default::default(),
                bias: wgpu::DepthBiasState { constant: 2, slope_scale: 2.0, clamp: 0.0 },
            }),
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let haupt_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("roehre-raum: Szene"),
            layout: Some(&pl(&haupt_layout)),
            vertex: wgpu::VertexState { module: &modul, entry_point: Some("haupt_ecke"), compilation_options: Default::default(), buffers: &[Some(ecken_layout)] },
            fragment: Some(wgpu::FragmentState { module: &modul, entry_point: Some("haupt_farbe"), compilation_options: Default::default(), targets: &[Some(HDR.into())] }),
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: TIEFE,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState { count: PROBEN, ..Default::default() },
            multiview_mask: None,
            cache: None,
        });
        let glanz_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("roehre-raum: Glanz"),
            layout: Some(&pl(&glanz_layout)),
            vertex: wgpu::VertexState { module: &modul, entry_point: Some("nach_ecke"), compilation_options: Default::default(), buffers: &[] },
            fragment: Some(wgpu::FragmentState { module: &modul, entry_point: Some("glanz_farbe"), compilation_options: Default::default(), targets: &[Some(HDR.into())] }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let nach_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("roehre-raum: Nachbearbeitung"),
            layout: Some(&pl(&nach_layout)),
            vertex: wgpu::VertexState { module: &modul, entry_point: Some("nach_ecke"), compilation_options: Default::default(), buffers: &[] },
            fragment: Some(wgpu::FragmentState { module: &modul, entry_point: Some("nach_farbe"), compilation_options: Default::default(), targets: &[Some(format.into())] }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        Ok(Self {
            bildformat,
            konsole,
            ecken,
            indizes,
            anzahl: netz.indizes.len() as u32,
            uniform,
            material_puffer,
            farben_textur,
            farben,
            eigenschaften,
            kachel,
            rand,
            vergleich,
            schatten,
            bildschatten,
            bildschatten_pipeline,
            schatten_pipeline,
            haupt_pipeline,
            nach_pipeline,
            glanz_pipeline,
            glanz_layout,
            schatten_layout,
            haupt_layout,
            nach_layout,
            ziele: None,
            srgb: format.is_srgb(),
        })
    }

    /// Ersetzt das Bild im Rahmen an der Wand durch ein eigenes (RGBA8, sRGB, Zeile für
    /// Zeile). Es wird mittig quadratisch zugeschnitten und auf die Texturgröße gebracht
    /// (Flächenmittel), danach wirkt es wie jede andere Raumtextur in Rohpixeln.
    pub fn wandbild_setzen(&self, queue: &wgpu::Queue, rgba: &[u8], breite: u32, hoehe: u32) {
        let g = texturen::GROESSE;
        let seite = breite.min(hoehe).max(1);
        let (x0, y0) = ((breite - seite) / 2, (hoehe - seite) / 2);
        let mut daten = Vec::with_capacity((g * g * 4) as usize);
        for y in 0..g {
            for x in 0..g {
                let (ax, ex) = (x0 + x * seite / g, x0 + ((x + 1) * seite / g).max(x * seite / g + 1));
                let (ay, ey) = (y0 + y * seite / g, y0 + ((y + 1) * seite / g).max(y * seite / g + 1));
                let mut summe = [0.0f32; 3];
                let mut zahl = 0.0;
                for sy in ay..ey.min(hoehe) {
                    for sx in ax..ex.min(breite) {
                        let i = ((sy * breite + sx) * 4) as usize;
                        for k in 0..3 {
                            summe[k] += zu_linear(rgba[i + k]);
                        }
                        zahl += 1.0;
                    }
                }
                for s in summe {
                    daten.push(zu_srgb(s / f32::max(zahl, 1.0)));
                }
                daten.push(255);
            }
        }
        ebene_schreiben(queue, &self.farben_textur, texturen::Material::Wandbild as u32, &daten, true);
    }

    /// Zahl der Dreiecke der Szene.
    pub fn dreiecke(&self) -> u32 {
        self.anzahl / 3
    }

    fn ziele_sichern(&mut self, device: &wgpu::Device, groesse: (u32, u32)) {
        if self.ziele.as_ref().map(|z| z.groesse) == Some(groesse) {
            return;
        }
        let glanz_groesse = (groesse.0.div_ceil(8).max(1), groesse.1.div_ceil(8).max(1));
        let textur_in = |g: (u32, u32), format, proben, usage| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some("roehre-raum: Ziel"),
                    size: wgpu::Extent3d { width: g.0, height: g.1, depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: proben,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage,
                    view_formats: &[],
                })
                .create_view(&Default::default())
        };
        let textur = |format, proben, usage| textur_in(groesse, format, proben, usage);
        self.ziele = Some(Ziele {
            groesse,
            farbe: textur(HDR, PROBEN, wgpu::TextureUsages::RENDER_ATTACHMENT),
            aufgeloest: textur(HDR, 1, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING),
            tiefe: textur(TIEFE, PROBEN, wgpu::TextureUsages::RENDER_ATTACHMENT),
            glanz: textur_in(glanz_groesse, HDR, 1, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING),
        });
    }

    /// Rendert den Raum in `ziel` (Größe `groesse`), mit dem Röhrenbild aus `flaeche`.
    #[allow(clippy::too_many_arguments)]
    pub fn zeichne(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        ziel: &wgpu::TextureView,
        groesse: (u32, u32),
        flaeche: &FlaechenZiel,
        material: &MaterialWerte,
        a: &Ansicht,
    ) {
        self.ziele_sichern(device, groesse);
        let ziele = self.ziele.as_ref().expect("gesichert");
        let seite = groesse.0 as f32 / groesse.1.max(1) as f32;
        // fern 40 m: der Park hinter dem Fenster reicht bis 17 m
        let mut projektion = perspektive(a.blickwinkel, seite, 0.03, 40.0);
        // außermittig: x_ndc += verschiebung (w = −z_Ansicht)
        projektion[2][0] = -a.verschiebung[0];
        projektion[2][1] = -a.verschiebung[1];
        let ansicht = mal(&projektion, &blick(a.auge, a.ziel));
        let licht = mal(&perspektive(125.0, 1.0, 0.08, 8.0), &blick(szene::LAMPE, [-0.2, 0.75, -0.1]));
        let stufen = flaeche.textur.mip_level_count() as f32 - 1.0;
        let mut w: Vec<f32> = Vec::with_capacity(52);
        w.extend(ansicht.iter().flatten());
        w.extend(licht.iter().flatten());
        w.extend([a.auge[0], a.auge[1], a.auge[2], a.zeit]);
        w.extend([szene::LAMPE[0], szene::LAMPE[1], szene::LAMPE[2], a.lampe]);
        w.extend([szene::BILD_MITTE[0], szene::BILD_MITTE[1], szene::BILD_MITTE[2], a.bildschirm]);
        let bild_halb = szene::bild_halb(self.bildformat);
        w.extend([bild_halb[0], bild_halb[1], stufen, a.flackern]);
        w.extend([a.nebel, a.korn, if self.srgb { 1.0 } else { 0.0 }, a.belichtung]);
        let fokus = geometrie::sub(szene::BILD_MITTE, a.auge);
        w.extend([geometrie::dot(fokus, fokus).sqrt(), a.unschaerfe, a.gluehen, 0.0]);
        w.extend([if a.rohpixel { 1.0 } else { 0.0 }, a.vignette, a.leben, 0.0]);
        w.extend(park_werte());
        w.extend(bild_licht().iter().flatten());
        let bytes: Vec<u8> = w.iter().flat_map(|f| f.to_le_bytes()).collect();
        queue.write_buffer(&self.uniform, 0, &bytes);
        let mut mw = *material;
        mw.seitenverhaeltnis = bild_halb[0] / bild_halb[1];
        queue.write_buffer(&self.material_puffer, 0, &mw.als_bytes());

        // 1. Schattenkarte
        let sg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("roehre-raum: Schatten"),
            layout: &self.schatten_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: self.uniform.as_entire_binding() }],
        });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("roehre-raum: Schatten"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.schatten,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.schatten_pipeline);
            pass.set_bind_group(0, &sg, &[]);
            pass.set_vertex_buffer(0, self.ecken.slice(..));
            pass.set_index_buffer(self.indizes.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..self.anzahl, 0, 0..1);
        }
        // 1b. Schattenkarte des Bildschirms
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("roehre-raum: Bildschatten"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.bildschatten,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.bildschatten_pipeline);
            pass.set_bind_group(0, &sg, &[]);
            pass.set_vertex_buffer(0, self.ecken.slice(..));
            pass.set_index_buffer(self.indizes.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..self.anzahl, 0, 0..1);
        }

        // 2. Szene
        let hg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("roehre-raum: Szene"),
            layout: &self.haupt_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: self.uniform.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: self.material_puffer.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&self.farben) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&self.eigenschaften) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(&self.kachel) },
                wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(&flaeche.ansicht_srgb) },
                wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::Sampler(&self.rand) },
                wgpu::BindGroupEntry { binding: 7, resource: wgpu::BindingResource::TextureView(&self.schatten) },
                wgpu::BindGroupEntry { binding: 8, resource: wgpu::BindingResource::Sampler(&self.vergleich) },
                wgpu::BindGroupEntry { binding: 9, resource: wgpu::BindingResource::TextureView(&self.bildschatten) },
            ],
        });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("roehre-raum: Szene"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &ziele.farbe,
                    depth_slice: None,
                    resolve_target: Some(&ziele.aufgeloest),
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Discard },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &ziele.tiefe,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Discard }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.haupt_pipeline);
            pass.set_bind_group(0, &hg, &[]);
            pass.set_vertex_buffer(0, self.ecken.slice(..));
            pass.set_index_buffer(self.indizes.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..self.anzahl, 0, 0..1);
        }

        // 3. Glanz: helle Anteile verkleinert (für das Glühen)
        let gg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("roehre-raum: Glanz"),
            layout: &self.glanz_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: self.uniform.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&ziele.aufgeloest) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.rand) },
            ],
        });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("roehre-raum: Glanz"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &ziele.glanz,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.glanz_pipeline);
            pass.set_bind_group(0, &gg, &[]);
            pass.draw(0..3, 0..1);
        }

        // 4. Nachbearbeitung
        let ng = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("roehre-raum: Nachbearbeitung"),
            layout: &self.nach_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: self.uniform.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&ziele.aufgeloest) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&ziele.glanz) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&self.rand) },
            ],
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("roehre-raum: Nachbearbeitung"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: ziel,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.nach_pipeline);
        pass.set_bind_group(0, &ng, &[]);
        pass.draw(0..3, 0..1);
    }
}

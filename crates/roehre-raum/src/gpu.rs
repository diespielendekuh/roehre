//! Gemeinsame GPU-Helfer der beiden Raumszenen: Bildformate, Texturfelder mit Mip-Stufen,
//! Kurzformen für Bindungen.

pub(crate) const HDR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
pub(crate) const TIEFE: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
pub(crate) const PROBEN: u32 = 4;

pub(crate) fn zu_linear(v: u8) -> f32 {
    let c = v as f32 / 255.0;
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

pub(crate) fn zu_srgb(c: f32) -> u8 {
    let c = c.clamp(0.0, 1.0);
    let s = if c <= 0.003_130_8 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 };
    (s * 255.0 + 0.5) as u8
}

/// Halbiert eine Ebene (2×2-Mittel); bei `srgb` in linearem Licht.
pub(crate) fn halbieren(daten: &[u8], g: u32, srgb: bool) -> Vec<u8> {
    let h = g / 2;
    let mut aus = Vec::with_capacity((h * h * 4) as usize);
    for y in 0..h {
        for x in 0..h {
            for k in 0..4 {
                let wert = |dx: u32, dy: u32| daten[(((y * 2 + dy) * g + x * 2 + dx) * 4 + k) as usize];
                if srgb && k < 3 {
                    let m = (zu_linear(wert(0, 0)) + zu_linear(wert(1, 0)) + zu_linear(wert(0, 1)) + zu_linear(wert(1, 1))) / 4.0;
                    aus.push(zu_srgb(m));
                } else {
                    aus.push(((wert(0, 0) as u32 + wert(1, 0) as u32 + wert(0, 1) as u32 + wert(1, 1) as u32 + 2) / 4) as u8);
                }
            }
        }
    }
    aus
}

pub(crate) fn texturfeld(device: &wgpu::Device, queue: &wgpu::Queue, ebenen: &[Vec<u8>], format: wgpu::TextureFormat, srgb: bool) -> (wgpu::Texture, wgpu::TextureView) {
    let g = ((ebenen[0].len() / 4) as f64).sqrt() as u32;
    let stufen = 32 - g.leading_zeros();
    let t = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("roehre-raum: Materialien"),
        size: wgpu::Extent3d { width: g, height: g, depth_or_array_layers: ebenen.len() as u32 },
        mip_level_count: stufen,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    for (ebene, daten) in ebenen.iter().enumerate() {
        ebene_schreiben(queue, &t, ebene as u32, daten, srgb);
    }
    let sicht = t.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
    (t, sicht)
}

/// Schreibt eine Ebene samt aller Mip-Stufen.
pub(crate) fn ebene_schreiben(queue: &wgpu::Queue, t: &wgpu::Texture, ebene: u32, daten: &[u8], srgb: bool) {
    let mut stufe = daten.to_vec();
    let mut groesse = t.width();
    for s in 0..t.mip_level_count() {
        queue.write_texture(
            wgpu::TexelCopyTextureInfo { texture: t, mip_level: s, origin: wgpu::Origin3d { x: 0, y: 0, z: ebene }, aspect: wgpu::TextureAspect::All },
            &stufe,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4 * groesse), rows_per_image: None },
            wgpu::Extent3d { width: groesse, height: groesse, depth_or_array_layers: 1 },
        );
        if groesse > 1 {
            stufe = halbieren(&stufe, groesse, srgb);
            groesse /= 2;
        }
    }
}

pub(crate) fn eintrag(binding: u32, ty: wgpu::BindingType, sicht: wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry { binding, visibility: sicht, ty, count: None }
}

pub(crate) const UNIFORM: wgpu::BindingType = wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None };

pub(crate) fn textur(dim: wgpu::TextureViewDimension, filterbar: bool) -> wgpu::BindingType {
    wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: filterbar }, view_dimension: dim, multisampled: false }
}

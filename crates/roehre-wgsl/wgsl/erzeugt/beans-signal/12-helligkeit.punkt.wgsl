// ERZEUGT aus fremden MIT-Shadern bzw. roehre (MIT OR Apache-2.0) — eigen/beans/signal.slangp, Pass 12 »helligkeit« (Herkunft: shader/fremd/mit/).
// Übersetzt von librashader 0.12.1 (slang → SPIR-V → naga → WGSL). Nicht von Hand ändern.
diagnostic(off, derivative_uniformity);
struct Push {
    SourceSize: vec4<f32>,
    OutputSize: vec4<f32>,
    roehre_verstaerkung: f32,
    roehre_kurve: f32,
    roehre_maske_px: f32,
    roehre_maske_hell: f32,
    roehre_maske_dunkel: f32,
}

struct UBO {
    MVP: mat4x4<f32>,
}

@group(0) @binding(3) 
var<uniform> params: Push;
@group(0) @binding(2) 
var Source: texture_2d<f32>;
var<private> vTexCoord_1: vec2<f32>;
var<private> FragColor: vec4<f32>;
@group(0) @binding(0) 
var<uniform> global: UBO;
@group(1) @binding(2) 
var _Source_sampler: sampler;

fn kodieren_u0028_vf3_u003b(c: ptr<function, vec3<f32>>) -> vec3<f32> {
    let _e37 = params.roehre_kurve;
    if (_e37 > 0.5f) {
        let _e39 = (*c);
        return pow(_e39, vec3<f32>(0.45454547f, 0.45454547f, 0.45454547f));
    }
    let _e41 = (*c);
    let _e43 = (*c);
    let _e48 = (*c);
    return mix((_e41 * 12.92f), ((pow(_e43, vec3<f32>(0.41666666f, 0.41666666f, 0.41666666f)) * 1.055f) - vec3(0.055f)), step(vec3<f32>(0.0031308f, 0.0031308f, 0.0031308f), _e48));
}

fn dekodieren_u0028_vf3_u003b(c_1: ptr<function, vec3<f32>>) -> vec3<f32> {
    let _e37 = params.roehre_kurve;
    if (_e37 > 0.5f) {
        let _e39 = (*c_1);
        return pow(_e39, vec3<f32>(2.2f, 2.2f, 2.2f));
    }
    let _e41 = (*c_1);
    let _e44 = (*c_1);
    let _e50 = (*c_1);
    return mix((_e41 / vec3(12.92f)), pow(((_e44 + vec3(0.055f)) / vec3(1.055f)), vec3<f32>(2.4f, 2.4f, 2.4f)), step(vec3<f32>(0.04045f, 0.04045f, 0.04045f), _e50));
}

fn lies_u0028_i1_u003b_i1_u003b(x: ptr<function, i32>, y: ptr<function, i32>) -> vec3<f32> {
    var param: vec3<f32>;

    let _e38 = (*x);
    let _e41 = params.SourceSize[0u];
    (*x) = clamp(_e38, 0i, (i32(_e41) - 1i));
    let _e45 = (*x);
    let _e46 = (*y);
    let _e48 = textureLoad(Source, vec2<i32>(_e45, _e46), 0i);
    param = _e48.xyz;
    let _e50 = dekodieren_u0028_vf3_u003b((&param));
    return _e50;
}

fn main_1() {
    var p: vec2<i32>;
    var l: vec3<f32>;
    var param_1: i32;
    var param_2: i32;
    var n: i32;
    var h: i32;
    var rand: f32;
    var ohne: vec3<f32>;
    var i: i32;
    var param_3: i32;
    var param_4: i32;
    var hell: f32;
    var param_5: vec3<f32>;
    var param_6: vec3<f32>;

    let _e49 = vTexCoord_1;
    let _e51 = params.SourceSize;
    p = vec2<i32>((_e49 * _e51.xy));
    let _e56 = p[0u];
    param_1 = _e56;
    let _e58 = p[1u];
    param_2 = _e58;
    let _e59 = lies_u0028_i1_u003b_i1_u003b((&param_1), (&param_2));
    l = _e59;
    let _e61 = params.roehre_maske_px;
    n = i32((_e61 + 0.5f));
    let _e64 = n;
    if (_e64 > 1i) {
        let _e66 = n;
        h = (_e66 / 2i);
        let _e68 = n;
        rand = select(1f, 0.5f, ((_e68 - (i32(floor((f32(_e68) / f32(2i)))) * 2i)) == 0i));
        ohne = vec3<f32>(0f, 0f, 0f);
        let _e78 = h;
        i = -(_e78);
        loop {
            let _e80 = i;
            let _e81 = h;
            if (_e80 <= _e81) {
                let _e84 = p[0u];
                let _e85 = i;
                param_3 = (_e84 + _e85);
                let _e88 = p[1u];
                param_4 = _e88;
                let _e89 = lies_u0028_i1_u003b_i1_u003b((&param_3), (&param_4));
                let _e90 = i;
                let _e92 = h;
                let _e94 = rand;
                let _e97 = ohne;
                ohne = (_e97 + (_e89 * select(1f, _e94, (abs(_e90) == _e92))));
                continue;
            } else {
                break;
            }
            continuing {
                let _e99 = i;
                i = (_e99 + 1i);
            }
        }
        let _e101 = n;
        let _e103 = ohne;
        ohne = (_e103 / vec3(f32(_e101)));
        let _e107 = ohne[0u];
        let _e109 = ohne[1u];
        let _e111 = ohne[2u];
        param_5 = vec3(max(_e107, max(_e109, _e111)));
        let _e115 = kodieren_u0028_vf3_u003b((&param_5));
        hell = _e115.x;
        let _e117 = ohne;
        let _e118 = l;
        let _e120 = params.roehre_maske_dunkel;
        let _e122 = params.roehre_maske_hell;
        let _e123 = hell;
        l = max(mix(_e117, _e118, vec3(mix(_e120, _e122, _e123))), vec3(0f));
    }
    let _e129 = l;
    let _e131 = params.roehre_verstaerkung;
    l = clamp((_e129 * _e131), vec3(0f), vec3(1f));
    let _e136 = l;
    param_6 = _e136;
    let _e137 = kodieren_u0028_vf3_u003b((&param_6));
    FragColor = vec4<f32>(_e137.x, _e137.y, _e137.z, 1f);
    return;
}

@fragment 
fn main(@location(0) vTexCoord: vec2<f32>) -> @location(0) vec4<f32> {
    vTexCoord_1 = vTexCoord;
    main_1();
    let _e3 = FragColor;
    return _e3;
}

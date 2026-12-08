struct View {
    center: vec2<f32>,
    // From map units to clip space.
    scale: vec2<f32>,
}
@group(0) @binding(0) var<uniform> view: View;

struct Varyings {
    @builtin(position) clip: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) map: vec2<f32>,
}

@vertex
fn vs_main(
    @location(0) position: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) offset: vec2<f32>,
    @location(3) size: vec2<f32>,
) -> Varyings {
    let map = position * size + offset;
    var out: Varyings;
    out.clip = vec4<f32>((map - view.center) * view.scale, 0.0, 1.0);
    out.color = color;
    out.map = map;
    return out;
}

fn hash(cell: vec2<i32>) -> f32 {
    var h = u32(cell.x) * 374761393u + u32(cell.y) * 668265263u;
    h = (h ^ (h >> 13u)) * 1274126177u;
    h = h ^ (h >> 16u);
    return f32(h & 0xffffu) / 65535.0;
}

fn noise(p: vec2<f32>) -> f32 {
    let cell = vec2<i32>(floor(p));
    let f = fract(p);
    let t = f * f * (3.0 - 2.0 * f);
    let top = mix(hash(cell), hash(cell + vec2<i32>(1, 0)), t.x);
    let bottom = mix(hash(cell + vec2<i32>(0, 1)), hash(cell + vec2<i32>(1, 1)), t.x);
    return mix(top, bottom, t.y) - 0.5;
}

@fragment
fn fs_main(in: Varyings) -> @location(0) vec4<f32> {
    // Paper: broad stains, mottling and fibers, fixed to the map.
    let paper = 1.0
        + noise(in.map / 310.0) * 0.12
        + noise(in.map / 90.0) * 0.06
        + noise(in.map / 23.0) * 0.035
        + noise(in.map / vec2<f32>(9.0, 3.5)) * 0.03;
    return vec4<f32>(in.color.rgb * paper, 1.0);
}

// Multiplies what is already drawn, like watercolor over ink.
@fragment
fn fs_wash(in: Varyings) -> @location(0) vec4<f32> {
    return vec4<f32>(in.color.rgb, 1.0);
}

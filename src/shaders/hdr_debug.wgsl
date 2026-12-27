@group(0) @binding(0) var hdr: texture_2d<f32>;

struct Vertex {
    @builtin(position) position: vec4<f32>,
    @location(0) @interpolate(flat) mode: u32,
}

@vertex
fn vertex(@builtin(vertex_index) id: u32, @builtin(instance_index) mode: u32) -> Vertex {
    let p = array(vec2(-1.,-1.), vec2(3.,-1.), vec2(-1.,3.))[id];
    return Vertex(vec4(p, 0., 1.), mode);
}

@fragment
fn fragment(in: Vertex) -> @location(0) vec4<f32> {
    let color = textureLoad(hdr, vec2<i32>(in.position.xy), 0);
    if in.mode == 1u {
        // Neutral linear on the left, native tone mapper and grade on the right.
        if in.position.x >= 0.5 * f32(textureDimensions(hdr).x) { discard; }
        return color;
    }
    let luma = dot(color.rgb, vec3(0.2126,0.7152,0.0722));
    if in.mode == 2u { return vec4(vec3(log2(1. + max(0., luma)) / log2(9.)), 1.); }
    if in.mode == 3u {
        // Match BloomPrefilter in lighting/local.rs, before spatial filtering.
        let peak = max(max(color.r, color.g), color.b);
        let knee = 1.15 * 0.04;
        let soft = clamp(peak - 1.15 + knee, 0., 2. * knee);
        let weight = max(peak - 1.15, soft * soft / (4. * knee + 0.00001));
        return vec4(color.rgb * weight / max(peak, 0.00001), 1.);
    }
    return vec4(select(vec3(0.), vec3(1.), color.rgb > vec3(1.)), 1.);
}

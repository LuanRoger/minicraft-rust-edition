struct Params {
    size: vec2<u32>,
    directions: u32,
    range: u32,
    level: u32,
    bounce: u32,
    view: u32,
    reference: u32,
}
@group(0) @binding(0) var<uniform> p: Params;
@group(0) @binding(1) var<storage, read> scene: array<vec4<f32>>;
@group(0) @binding(2) var<storage, read> previous: array<vec4<f32>>;
@group(0) @binding(3) var<storage, read_write> current: array<vec4<f32>>;
@group(0) @binding(4) var<storage, read_write> reflected: array<vec4<f32>>;
@group(0) @binding(5) var output_image: texture_storage_2d<rgba16float, write>;

fn index_of(q: vec2<i32>) -> u32 {
    return u32(q.y) * p.size.x + u32(q.x);
}

// Grid DDA. Alpha carries transmittance, never opacity. A probe on a
// reflector samples its surroundings, skipping only its starting cell.
fn trace(origin: vec2<f32>, ray: vec2<f32>, start: f32, end: f32) -> vec4<f32> {
    let point = origin + ray * start;
    var q = vec2<i32>(floor(point));
    let step_dir = vec2<i32>(sign(ray));
    let stride = 1.0 / abs(ray);
    var next = (vec2<f32>(q) + step(vec2<f32>(0.), ray) - point) / ray + start;
    for (var i = 0; i < 100; i++) {
        if any(q < vec2<i32>(0)) || any(q >= vec2<i32>(p.size)) { break; }
        let id = index_of(q);
        let material = scene[id];
        if material.w > 0.0 && (start > 0.0 || i > 0) {
            var energy = select(vec3<f32>(0.), material.rgb, material.w == 2.);
            if p.bounce == 1u { energy = reflected[id].rgb; }
            return vec4<f32>(energy, 0.);
        }
        if min(next.x,next.y) >= end { break; }
        if next.x < next.y {
            next.x += stride.x;
            q.x += step_dir.x;
        } else {
            next.y += stride.y;
            q.y += step_dir.y;
        }
    }
    return vec4<f32>(0.,0.,0.,1.);
}

// A coarse probe stores four consecutive angular children per fine bin.
fn parent(q: vec2<i32>, size: vec2<i32>, first: u32, count: u32) -> vec4<f32> {
    if any(q < vec2<i32>(0)) || any(q >= size) { return vec4<f32>(0.,0.,0.,1.); }
    let i = u32(q.y * size.x + q.x)*count + first;
    return (previous[i]+previous[i+1u]+previous[i+2u]+previous[i+3u])*0.25;
}

fn interval(id: u32) -> vec4<f32> {
    let spacing = 1u << p.level;
    let count = p.directions * spacing * spacing;
    let size = p.size / spacing;
    let pixel = id / count;
    let q = vec2<u32>(pixel % size.x, pixel / size.x);
    let origin = (vec2<f32>(q)+0.5)*f32(spacing);
    let angle = (f32(id % count)+0.5)*6.28318530718/f32(count);
    let ray = vec2<f32>(cos(angle),sin(angle));
    let ends = array<f32,4>(0.,2.,8.,f32(p.range));
    let near = trace(origin,ray,ends[p.level],ends[p.level+1u]);
    if p.level == 2u || near.a == 0. { return near; }
    let coarse = vec2<f32>(q)*0.5 - 0.25;
    let lo = vec2<i32>(floor(coarse));
    let f = fract(coarse);
    let dims = vec2<i32>(size/2u);
    let first = (id%count)*4u;
    let n = count*4u;
    let far = mix(
        mix(parent(lo,dims,first,n),parent(lo+vec2<i32>(1,0),dims,first,n),f.x),
        mix(parent(lo+vec2<i32>(0,1),dims,first,n),parent(lo+vec2<i32>(1,1),dims,first,n),f.x),f.y);
    return vec4<f32>(near.rgb + near.a * far.rgb, near.a * far.a);
}

@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x + id.y * 65536u;
    let cells = p.size.x * p.size.y;
    if p.level < 3u {
        if i < cells * p.directions { current[i] = interval(i); }
        return;
    }
    if i >= cells { return; }
    let material = scene[i];
    var mean = vec4<f32>(0.);
    for (var j = 0u; j < p.directions; j++) { mean += previous[i*p.directions+j]; }
    mean /= f32(p.directions);
    if p.bounce == 0u {
        reflected[i] = vec4<f32>(select(vec3<f32>(0.),mean.rgb*material.rgb,material.w == 1.),0.);
    }
    var value = mean.rgb;
    if p.view == 1u { value = select(vec3<f32>(0.),material.rgb,material.w == 2.); }
    if p.view == 2u { value = vec3<f32>(min(1.,material.w)); }
    if p.view == 3u { value = select(vec3<f32>(0.),material.rgb,material.w == 1.); }
    if p.view == 4u { value = reflected[i].rgb; }
    if p.view == 5u { value = vec3<f32>(mean.a); }
    if p.reference == 1u && p.view == 0u && material.w > 0. {
        value = select(material.rgb*0.12 + reflected[i].rgb,material.rgb,material.w==2.);
    }
    textureStore(output_image,vec2<u32>(i%p.size.x,i/p.size.x),vec4<f32>(value,mean.a));
}

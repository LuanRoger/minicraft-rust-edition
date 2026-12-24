@group(0) @binding(0) var<storage, read> particles: array<Particle>;
// Slot plus generation seed. Slot reuse must not transfer retention.
@group(0) @binding(1) var<storage, read_write> retained: array<vec2<u32>, 32>;
@group(0) @binding(2) var<uniform> camera: vec4<f32>;
@group(0) @binding(3) var sources: texture_storage_2d<rgba32float, write>;

@compute @workgroup_size(32)
fn select_lights(@builtin(local_invocation_index) lane: u32) {
    let budget = textureDimensions(sources).x;
    if lane >= budget { return; }
    let old = retained[lane];
    let count = arrayLength(&particles);
    var best = count;
    var distance = 1e20;
    // Disjoint stripes of the additive ring: bounded selection, no duplicates,
    // and stable membership regardless of other lanes' candidate order.
    for (var slot = count / 2u + 1u + 2u * lane; slot < count; slot += 2u * budget) {
        if particles[slot].lifetime <= 0.0 { continue; }
        let p = particles[slot];
        if p.height <= 0.0 || any(abs(p.position - camera.xy) > camera.zw + 20.0)
            || p.color.a * firefly_pulse(p) <= 0.0 { continue; }
        let held = old.x == slot && old.y == p.seed;
        let score = length(p.position - camera.xy) - select(0.0, 12.0, held);
        if score < distance {
            best = slot;
            distance = score;
        }
    }
    var light = vec4(0.0);
    retained[lane] = vec2(count, 0u);
    if best < count {
        let p = particles[best];
        retained[lane] = vec2(best, p.seed);
        light = vec4(p.position, p.height, 0.3 * p.color.a * firefly_pulse(p));
    }
    textureStore(sources, vec2<i32>(i32(lane), 0), light);
}

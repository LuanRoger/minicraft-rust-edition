struct Impact {
    position: vec2<f32>,
    height: f32,
    material: u32,
    intensity: f32,
    tick: u32,
    seed: u32,
    slot: u32,
}

struct Impacts {
    attempted: atomic<u32>,
    dropped: atomic<u32>,
    events: array<Impact>,
}

@group(0) @binding(7) var<storage, read> surfaces: array<u32>;
@group(0) @binding(8) var<storage, read_write> impacts: Impacts;
@group(0) @binding(9) var<storage, read_write> winners: array<atomic<u32>>;
@group(0) @binding(10) var<storage, read_write> ripples: array<vec4<f32>>;
@group(0) @binding(11) var ripple_map: texture_storage_2d<rgba32float, write>;

fn surface_at(position: vec2<f32>, rain: bool) -> vec2<f32> {
    let tile = vec2<i32>(floor(position / 16.0));
    let chunk = tile >> vec2<u32>(6u);
    let ring = (chunk % 5 + 5) % 5;
    let page = (ring.y * 5 + ring.x) * 4098;
    if any(vec2(surfaces[page], surfaces[page + 1]) != bitcast<vec2<u32>>(chunk)) {
        return vec2(0.0);
    }
    let local = tile - chunk * 64;
    let data = surfaces[page + 2 + local.y * 64 + local.x];
    let material = f32(data & 255u);
    let delta = position - (vec2<f32>(tile) * 16.0 + 8.0);
    let radius = f32((data >> 16u) & 255u);
    let blocker = rain && radius > 0.0 && dot(delta, delta) <= radius * radius;
    // A raised blocker is dry even if it straddles a wet surface.
    return select(vec2(0.0, material), vec2(f32((data >> 8u) & 255u), 5.0), blocker);
}

fn collide(p: ptr<function, Particle>, previous: vec3<f32>, rain: bool, tick: u32, slot: u32) {
    let next = vec3((*p).position, (*p).height);
    if !rain {
        if next.z <= 0.0 || surface_at(next.xy, false).y == 0.0 {
            (*p).lifetime = 0.0;
        }
        return;
    }
    // Above the tallest collider, only check that the destination is loaded.
    if next.z > 44.0 {
        if surface_at(next.xy, false).y == 0.0 { (*p).lifetime = 0.0; }
        return;
    }
    // With bounded velocity, four probes are less than one world pixel apart.
    var low = 0.0;
    for (var i = 0u; i <= 4u; i++) {
        var high = f32(i) * 0.25;
        let probe = mix(previous, next, high);
        let surface = surface_at(probe.xy, rain);
        if surface.y == 0.0 {
            (*p).lifetime = 0.0;
            return;
        }
        if probe.z > surface.x {
            low = high;
            continue;
        }
        (*p).lifetime = 0.0;
        if (*p).vertical_velocity >= 0.0 { return; }
        for (var j = 0u; j < 4u; j++) {
            let mid = (low + high) * 0.5;
            let point = mix(previous, next, mid);
            let middle = surface_at(point.xy, true);
            if middle.y != 0.0 && point.z <= middle.x { high = mid; }
            else { low = mid; }
        }
        let hit = mix(previous, next, high);
        let hit_surface = surface_at(hit.xy, true);
        let event = atomicAdd(&impacts.attempted, 1u);
        if event < arrayLength(&impacts.events) {
            impacts.events[event] = Impact(hit.xy, hit_surface.x, u32(hit_surface.y),
                clamp(-(*p).vertical_velocity / 210.0, 0.0, 1.0), tick, (*p).seed, slot);
        } else {
            atomicAdd(&impacts.dropped, 1u);
        }
        return;
    }
}

fn splash_slots(rain_slots: u32) -> u32 {
    return min(512u, rain_slots / 4u);
}

@compute @workgroup_size(64)
fn consume_impacts(@builtin(global_invocation_id) id: vec3<u32>) {
    let index = id.x;
    let count = min(atomicLoad(&impacts.attempted), arrayLength(&impacts.events));
    if index >= count { return; }
    let hit = impacts.events[index];
    var rank = index;
    if input.ordered_impacts != 0u {
        // Paused direct replay only. One impact per slot per tick.
        rank = 0u;
        for (var i = 0u; i < count; i++) {
            let other = impacts.events[i];
            rank += u32(other.tick < hit.tick || (other.tick == hit.tick && other.slot < hit.slot));
        }
    }
    let wet = hit.material <= 2u;
    if wet {
        let cell = vec2<i32>(floor(hit.position / 32.0));
        let ring = (cell % 160 + 160) % 160;
        // Intensity, then rank, then the original queue address for resolve.
        let key = (u32(hit.intensity * 255.0) << 19u) | (rank << 10u) | (index + 1u);
        atomicMax(&winners[ring.y * 160 + ring.x], key);
    }
    let half_pool = arrayLength(&state) / 2u;
    let alpha = (half_pool + 1u) / 2u;
    let budget = splash_slots(alpha / 4u);
    if rank >= budget { return; }
    let lane = (input.first_tick * 17u + rank) % budget;
    let slot = half_pool + 2u * (alpha - budget + lane);
    if state[slot].lifetime > 0.0 { return; }
    let angle = random(hit.seed, 99u) * 6.2831853;
    let velocity = vec2(cos(angle), sin(angle)) * (4.0 + 12.0 * hit.intensity);
    state[slot] = Particle(hit.position, velocity, hit.height, select(11.0, 22.0, wet),
        0.0, 0.36, hit.height, 0.0, SPLASH_SIZE, hit.seed,
        select(vec4(0.76, 0.61, 0.42, 0.68), vec4(0.62, 0.85, 1.0, 0.95), wet));
    if input.count_lifecycle != 0u { atomicAdd(&dropped[3].occupied, 1u); }
}

@compute @workgroup_size(64)
fn resolve_ripples(@builtin(global_invocation_id) id: vec3<u32>) {
    let index = id.x;
    if index >= arrayLength(&ripples) { return; }
    let key = atomicLoad(&winners[index]);
    var ripple = ripples[index];
    if key != 0u {
        let hit = impacts.events[(key & 1023u) - 1u];
        let age = f32(input.first_tick + input.step_count - 1u - hit.tick) * DT;
        ripple = vec4(hit.position, hit.intensity, age);
    } else if ripple.z > 0.0 {
        // Rebases are whole 160-bin rings, so the owning index is unchanged.
        ripple = vec4(ripple.xy - input.shift, ripple.zw);
        ripple.w += f32(input.step_count) * DT;
        if ripple.w >= 0.65 { ripple.z = 0.0; }
    }
    ripples[index] = ripple;
    textureStore(ripple_map, vec2<i32>(i32(index % 160u), i32(index / 160u)), ripple);
}

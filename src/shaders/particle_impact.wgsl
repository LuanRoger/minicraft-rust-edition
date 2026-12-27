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
    thinned: atomic<u32>,
    dropped: atomic<u32>,
    events: array<Impact>,
}

@group(0) @binding(7) var<storage, read> surfaces: array<u32>;
@group(0) @binding(8) var<storage, read_write> impacts: Impacts;
@group(0) @binding(9) var<storage, read_write> winners: array<atomic<u32>>;
@group(0) @binding(10) var<storage, read_write> ripples: array<vec4<f32>>;
@group(0) @binding(11) var ripple_map: texture_storage_2d<rgba32float, write>;

fn surface_page(chunk: vec2<i32>) -> i32 {
    let ring = (chunk % 5 + 5) % 5;
    return ring.y * 5 + ring.x;
}

fn surface_at(position: vec2<f32>) -> u32 {
    let tile = vec2<i32>(floor(position / 16.0));
    let chunk = tile >> vec2<u32>(6u);
    let page = surface_page(chunk) * 4098;
    if any(vec2(surfaces[page], surfaces[page + 1]) != bitcast<vec2<u32>>(chunk)) {
        return 0u;
    }
    let local = tile - chunk * 64;
    return surfaces[page + 2 + local.y * 64 + local.x];
}

fn receiver_at(position: vec2<f32>, height: f32, step: u32) -> u32 {
    // Project exactly as in sprite_vertex; map north to the top sheet row.
    let projected = position + vec2(0.0, height);
    let data = surface_at(projected);
    let material = data & 255u;
    let pixel = vec2<u32>(vec2<i32>(floor(projected)) & vec2(15));
    let rows = arrayLength(&surfaces) - 56u;
    if height == 0.0 {
        if material == 5u { return 6u; }
        if material > 2u { return material; }
        let quadrant = pixel.x / 8u + pixel.y / 8u * 2u;
        let code = (data >> (8u + quadrant * 5u)) & 31u;
        if code == 0u { return material; }
        let layer = (code - 1u) % 9u;
        let row = rows + 32u + layer / 3u * 8u + 7u - pixel.y % 8u;
        if (surfaces[row] & (1u << (layer % 3u * 8u + pixel.x % 8u))) == 0u {
            return select(3u, 4u, code > 9u);
        }
        return material;
    }
    if material <= 2u || u32(height) != ((data >> 8u) & 255u) { return 0u; }
    if material == 5u { return 6u; }
    let row = 15u - pixel.y;
    var x = i32(pixel.x);
    let cactus = data >> 24u == 2u;
    if !cactus {
        let center = floor(projected / 16.0) * 16.0 + 8.0;
        let wind = input.steps[step].gust;
        if input.sway != 0u { x -= strip_offset(f32(row), crown_sway(center, wind)); }
    }
    if x < 0 || x >= 16 { return 0u; }
    let mask = surfaces[rows + row + select(0u, 16u, cactus)];
    return select(0u, select(5u, 7u, cactus), (mask & (1u << u32(x))) != 0u);
}

fn collide(p: ptr<function, Particle>, previous: vec3<f32>, rain: bool, tick: u32, slot: u32) {
    let next = vec3((*p).position, (*p).height);
    if !rain {
        if next.z <= 0.0 || surface_at(next.xy) == 0u {
            (*p).lifetime = 0.0;
        }
        return;
    }
    // Four discrete planes: solve in flight order, then query the crossed
    // pixel, even when both segment endpoints belong to other tiles.
    if next.z > 44.0 { return; }
    for (var i = 0u; i < 4u; i++) {
        let height = array(44.0, 32.0, 19.0, 0.0)[i];
        if previous.z <= height || next.z > height { continue; }
        let fraction = (previous.z - height) / max(previous.z - next.z, 0.00001);
        let hit = mix(previous.xy, next.xy, fraction);
        let material = receiver_at(hit, height, tick - input.first_tick);
        if material == 0u { continue; }
        (*p).lifetime = 0.0;
        if input.suppress_impacts != 0u { return; }
        // Reserve a quarter of the queue for drips and bursts. Use the
        // four-tick limit even on fast frames so the same seeds survive.
        let limit = arrayLength(&impacts.events) * 60u * 3u / 16u;
        let slots = arrayLength(&state) / 16u;
        if slots > limit {
            let grid = rain_grid();
            let lanes = min(slots, u32(grid.x * grid.y) * RAIN_LANES);
            if random((*p).seed, 101u) * f32(lanes) >= f32(limit) {
                atomicAdd(&impacts.thinned, 1u);
                return;
            }
        }
        let event = atomicAdd(&impacts.attempted, 1u);
        if event < arrayLength(&impacts.events) {
            impacts.events[event] = Impact(hit, height, material,
                clamp(-(*p).vertical_velocity / 210.0, 0.0, 1.0), tick, (*p).seed, slot);
        } else {
            atomicAdd(&impacts.dropped, 1u);
        }
        return;
    }
    if next.z <= 0.0 { (*p).lifetime = 0.0; }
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
        // Replay: stable rank within a tick regardless of frame grouping.
        rank = 0u;
        for (var i = 0u; i < count; i++) {
            let other = impacts.events[i];
            rank += u32(other.tick == hit.tick && other.slot < hit.slot);
        }
    }
    let wet = hit.material <= 2u;
    if wet {
        let cell = vec2<i32>(floor(hit.position / 32.0));
        let ring = (cell % 160 + 160) % 160;
        // Intensity, then rank, then the original queue address for resolve.
        let key = ((hit.tick - input.first_tick) << 27u)
            | (u32(hit.intensity * 255.0) << 19u) | (rank << 10u) | (index + 1u);
        atomicMax(&winners[ring.y * 160 + ring.x], key);
    }
    let half_pool = arrayLength(&state) / 2u;
    let alpha = (half_pool + 1u) / 2u;
    let budget = splash_slots(alpha / 4u);
    let stride = max(1u, budget / 24u);
    if rank >= budget || (input.ordered_impacts != 0u &&
        (rank >= stride || hit.tick - input.first_tick >= budget)) { return; }
    let lane = select((input.first_tick * 17u + rank) % budget,
        (hit.tick * stride + rank) % budget, input.ordered_impacts != 0u);
    let slot = half_pool + 2u * (alpha - budget + lane);
    if state[slot].lifetime > 0.0 { return; }
    let angle = random(hit.seed, 99u) * 6.2831853;
    let stone = hit.material == 6u;
    let grass = hit.material == 4u;
    let canopy = hit.material == 5u || hit.material == 7u;
    let velocity = vec2(cos(angle), sin(angle)) * select(6.0, 20.0, stone || canopy);
    var tint = vec4(0.23, 0.15, 0.06, 0.63);
    if wet { tint = vec4(0.62, 0.85, 1.0, 0.95); }
    if grass { tint = vec4(0.33, 0.60, 0.26, 0.46); }
    if stone { tint = vec4(0.92, 0.94, 1.0, 0.94); }
    if canopy { tint = vec4(0.44, 0.79, 0.37, 0.85); }
    let lag = f32(input.first_tick + input.step_count - 1u - hit.tick);
    let age = lag * DT;
    let speed = select(select(8.0, 14.0, stone || canopy), 22.0, wet);
    let height = hit.height + age * (speed - 46.0 * (age + DT));
    state[slot] = Particle(hit.position + velocity * age, velocity, height, speed - 92.0 * age,
        age, select(0.22, 0.36, wet), hit.height, 0.0, SPLASH_SIZE, hit.seed, tint);
    if hit.material == 5u && (hit.seed & 7u) == 1u {
        let side = select(-1.0, 1.0, (hit.seed & 8u) != 0u);
        let edge = floor(hit.position.x / 16.0) * 16.0 + 8.0 + side * 6.5;
        let bead = vec2(edge, hit.position.y);
        state[slot] = Particle(bead, vec2(0.0), hit.height, -10.0,
            age, 1.12, 0.0, 0.24, SPLASH_SIZE, hit.seed, vec4(0.65, 0.87, 0.94, 0.94));
    }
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

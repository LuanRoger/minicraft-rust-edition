struct Spawn {
    count: u32,
    cursor: u32,
    sites: array<vec4<u32>, 2>,
}

struct Step {
    emitters: array<Spawn, 3>,
    rain: f32,
    night: f32,
    gust: vec4<f32>,
    cloud: vec4<f32>,
    ground: vec2<f32>,
}

struct Input {
    step_count: u32,
    seed: u32,
    first_tick: u32,
    revision: u32,
    @align(16) wind: Wind,
    region: vec4<f32>,
    steps: array<Step, 4>,
    lifetime_scale: vec4<f32>,
    count_lifecycle: u32,
    ordered_impacts: u32,
    shift: vec2<f32>,
    origin: vec2<i32>,
    sway: u32,
    suppress_impacts: u32,
    prior_edge: vec2<f32>,
    fresh_pages: u32,
    resized: u32,
    plane: vec4<f32>,
    shape: vec4<f32>,
}

fn lifetime_multiplier(effect: u32) -> f32 {
    let scale = input.lifetime_scale[effect];
    return select(1.0, scale, scale > 0.0);
}

struct SpawnLosses {
    occupied: atomic<u32>,
    over_budget: atomic<u32>,
}

@group(0) @binding(0) var<storage, read_write> state: array<Particle>;
@group(0) @binding(1) var<storage, read_write> dropped: array<SpawnLosses, 4>;
@group(0) @binding(2) var<uniform> input: Input;
struct Site {
    center: vec2<f32>,
    id: vec2<u32>,
    height: f32,
    radius: f32,
}
@group(0) @binding(3) var<storage, read> sites: array<Site>;

const DT: f32 = 1.0 / 60.0;

fn random(seed: u32, lane: u32) -> f32 {
    return f32(mix_bits(seed ^ lane) >> 8u) * (1.0 / 16777216.0);
}

fn spawn(style: u32, site: Site, tick: u32) -> Particle {
    let seed = mix_bits(site.id.x ^ mix_bits(site.id.y) ^ mix_bits(tick) ^ mix_bits(input.seed) ^ mix_bits(style));
    let jitter = vec2(random(seed, 1u), random(seed, 2u)) - 0.5;
    var p = Particle(
        site.center + jitter * (2.0 * site.radius),
        jitter * 8.0,
        site.height * (0.65 + random(seed, 3u) * 0.35),
        -1.5,
        0.0,
        5.0 + random(seed, 4u) * 3.0,
        random(seed, 5u) * 6.283185,
        (random(seed, 6u) - 0.5) * 4.0,
        4.0 + floor(random(seed, 8u) * 2.0),
        seed,
        mix(vec4(0.42, 0.62, 0.08, 1.0), vec4(0.98, 0.38, 0.04, 1.0), random(seed, 9u)),
    );
    if style == 1u {
        p.lifetime = 4.0 + 6.0 * random(seed, 4u);
        p.vertical_velocity = 0.0;
        p.size = 2.0;
        p.color = select(vec4(1.0, 0.91, 0.39, 0.78), vec4(0.85, 0.61, 0.37, 0.55), site.height < 6.0);
    } else if style == 2u {
        // Symmetric cores don't rotate. Keep their home in the two angle fields.
        p.rotation = site.center.x;
        p.angular_velocity = site.center.y;
        p.lifetime = 5.0 + 9.0 * random(seed, 4u);
        p.size = 2.0;
        p.color = vec4(0.05, 0.85, 0.9, 1.0);
        if site.height < 3.0 {
            p.color = vec4(1.0, 0.22, 0.018, 1.0);
            p.lifetime = 1.4 + random(seed, 4u) * 1.5;
            p.size = 1.0;
        }
    }
    return p;
}

// 64 px camera hysteresis + 48 px maximum drift + 32 px spare.
// The lower edge also covers 132 px of projected fall.
const RAIN_INSET = vec2(368.0, 236.0);
const RAIN_LANES = 24u;

fn rain_grid() -> vec2<i32> {
    let span = input.region.zw - input.region.xy - RAIN_INSET - 368.0;
    return max(vec2(1), vec2<i32>(ceil(span / 64.0)) + 1);
}

fn raindrop(index: u32, step: u32) -> Particle {
    var drop: Particle;
    let sample = input.steps[step];
    if sample.rain <= 0.0 { return drop; }
    let tick = input.first_tick + step;
    let corner = vec2<i32>(floor((input.region.xy + RAIN_INSET) / 64.0));
    let size = rain_grid();
    let cells = u32(size.x * size.y);
    let lane = index / cells;
    if lane >= RAIN_LANES { return drop; }
    let ring = vec2<i32>(i32(index) % size.x, i32(index % cells) / size.x);
    let start = corner + input.origin / 64;
    let global = start + ((ring - start) % size + size) % size;
    let local = global - input.origin / 64;
    let key = mix_bits(bitcast<u32>(global.x) * 0x9e3779b9u
        ^ bitcast<u32>(global.y) * 0x85ebca6bu ^ mix_bits(lane) ^ input.seed);
    let elapsed = (tick % 60u + 60u - key % 60u) % 60u;
    if elapsed != 0u {
        if step != 0u || tick < elapsed { return drop; }
        let old = vec2<i32>(floor((input.prior_edge + RAIN_INSET) / 64.0));
        if input.resized == 0u && all(local >= old) && all(local < old + size) {
            // Sixteen 64 px rain cells per chunk. Backfill only the pages
            // that arrived after the camera moved, never the entire view.
            let page = surface_page(local >> vec2<u32>(4u));
            if (input.fresh_pages & (1u << u32(page))) == 0u { return drop; }
        }
    }
    let seed = mix_bits(key ^ mix_bits(tick - elapsed));
    let birth = 64.0 * (vec2<f32>(local) + vec2(random(seed, 0u), random(seed, 1u)));
    let plane = vec4(sample.cloud.xy, input.plane.zw);
    let shape = vec4(sample.cloud.z, input.shape.yzw);
    let overhead = cloud_density(birth, plane, shape);
    // A broad front keeps raining between clouds. Thin cosmetic candidates
    // by a stable hash before they can put pressure on the impact queue.
    if random(seed, 6u) >= sample.rain * (0.48 + 0.27 * overhead) { return drop; }
    let height = 84.0 + random(seed, 2u) * 48.0;
    let speed = 150.0 + random(seed, 3u) * 60.0;
    let age = f32(elapsed) * DT;
    let z = height - speed * age;
    if z <= 0.0 || age >= lifetime_multiplier(3u) { return drop; }
    if elapsed != 0u {
        for (var i = 0u; i < 3u; i++) {
            let h = array(44.0, 32.0, 19.0)[i];
            if z <= h && receiver_at(birth + sample.ground * ((height - h) / speed), h, step) != 0u { return drop; }
        }
    }
    let position = birth + sample.ground * age;
    if surface_at(position) == 0u { return drop; }
    return Particle(position, sample.ground, z, -speed, age, lifetime_multiplier(3u),
        0.0, 0.0, RAIN_SIZE, seed, vec4(0.57, 0.79, 1.0, 0.62 + random(seed, 4u) * 0.36));
}

fn integrate(p: ptr<function, Particle>, style: u32, rain: bool, step: u32) {
    let tick = input.first_tick + step;
    let response = input.wind.effects[min(style, 1u)];
    var wind = input.wind;
    if input.plane.z > 0.0 { wind.ground = input.steps[step].ground; }
    let flow = target_wind(*p, tick, input.first_tick, input.seed, wind, response);
    let phase = random((*p).seed, 10u) * 6.283185;
    var goal = flow;
    var drag = response.drag;
    if rain {
        drag = 5.0;
    } else if style == 0u {
        let flutter = sin(phase + (*p).age * 4.5);
        goal.x += flutter * response.turbulence * 0.35;
        goal *= 18.0 / max(18.0, length(goal));
        (*p).vertical_velocity = clamp((*p).vertical_velocity - response.gravity * DT,
            -response.terminal_speed, response.terminal_speed);
        (*p).rotation += ((*p).angular_velocity + flutter * 1.3) * DT;
    } else if style == 1u {
        goal *= 0.25;
        let hover = 6.0 + 2.0 * sin(phase + (*p).age * 1.7);
        (*p).vertical_velocity = clamp(hover - (*p).height - response.gravity,
            -response.terminal_speed, response.terminal_speed);
    } else {
        let home = vec2((*p).rotation, (*p).angular_velocity);
        let turn = phase + (*p).age * 1.3;
        goal = flow * 0.14 + vec2(cos(turn), sin(turn)) * 4.0 + (home - (*p).position) * 0.55;
        drag = 2.6;
        (*p).vertical_velocity = 10.0 + 3.0 * sin(turn) - (*p).height;
        if (*p).color.r > 0.9 { (*p).vertical_velocity = 9.0; }
        (*p).color.a = input.steps[step].night;
    }
    (*p).velocity += (goal - (*p).velocity) * (1.0 - exp(-drag * DT));
    (*p).position += (*p).velocity * DT;
    (*p).height += (*p).vertical_velocity * DT;
}

@compute @workgroup_size(64)
fn simulate(@builtin(global_invocation_id) invocation: vec3<u32>) {
    let slot = invocation.x;
    let count = arrayLength(&state);
    if slot >= count {
        return;
    }
    let half_pool = count / 2u;
    let effect = slot / half_pool;
    let style = select(0u, 1u + (slot - half_pool) % 2u, effect == 1u);
    let total = select(half_pool, (half_pool + 2u - style) / 2u, effect == 1u);
    let budget = select(total, total - total / 4u, style == 1u);
    let local_slot = select(slot, (slot - half_pool) / 2u, effect == 1u);
    let secondary = style == 1u && local_slot >= total - splash_slots(total - budget);
    let rain = local_slot >= budget && !secondary;
    var particle: Particle;
    var dirty = state[slot].lifetime > 0.0;
    if secondary && input.suppress_impacts != 0u {
        if dirty { state[slot].lifetime = 0.0; }
        return;
    }
    var spawned = 0u;
    var retired = 0u;
    if dirty {
        particle = state[slot];
        particle.position -= input.shift;
        if style == 2u {
            particle.rotation -= input.shift.x;
            particle.angular_velocity -= input.shift.y;
        }
        // Resizing changes the rain ring's slot-to-cell mapping.
        if (rain && input.resized != 0u && input.step_count != 0u)
            || any(particle.position < input.region.xy) || any(particle.position > input.region.zw) {
            particle.lifetime = 0.0;
            retired += 1u;
        }
    }
    for (var step = 0u; step < input.step_count; step++) {
        if particle.lifetime > 0.0 {
            particle.age += DT;
            if particle.age >= particle.lifetime {
                particle.lifetime = 0.0;
            } else {
                if secondary && particle.angular_velocity > 0.0 {
                    // A bead hangs beneath a canopy edge before falling.
                    if particle.age >= particle.angular_velocity {
                        let previous = vec3(particle.position, particle.height);
                        particle.vertical_velocity -= 225.0 * DT;
                        particle.height += particle.vertical_velocity * DT;
                        particle.position += input.steps[step].ground * (0.36 * DT);
                        collide(&particle, previous, true, input.first_tick + step, slot);
                    }
                } else if secondary {
                    particle.vertical_velocity -= 92.0 * DT;
                    particle.position += particle.velocity * DT;
                    particle.height += particle.vertical_velocity * DT;
                    if particle.height < particle.rotation { particle.lifetime = 0.0; }
                } else {
                    let previous = vec3(particle.position, particle.height);
                    integrate(&particle, style, rain, step);
                    if rain || style == 0u {
                        collide(&particle, previous, rain, input.first_tick + step, slot);
                    }
                }
            }
            if particle.lifetime == 0.0 { retired += 1u; }
        }

        if secondary { continue; }
        if rain {
            let drop = raindrop(local_slot - budget, step);
            if drop.lifetime > 0.0 {
                if particle.lifetime > 0.0 { retired += 1u; }
                particle = drop;
                spawned += 1u;
                dirty = true;
            }
            continue;
        }

        // The request covers consecutive ring slots. Only the invocation that owns
        // each slot can update, retire or spawn into it.
        let request = input.steps[step].emitters[style];
        let offset = (local_slot + budget - request.cursor) % budget;
        let limit = min(budget, 8u);
        if offset == 0u && request.count > limit {
            atomicAdd(&dropped[style].over_budget, request.count - limit);
        }
        if offset < min(request.count, limit) {
            if particle.lifetime > 0.0 {
                atomicAdd(&dropped[style].occupied, 1u);
            } else {
                let site = sites[request.sites[offset / 4u][offset % 4u]];
                particle = spawn(style, site, input.first_tick + step);
                spawned += 1u;
                particle.lifetime *= lifetime_multiplier(style);
                if style == 2u { particle.color.a = input.steps[step].night; }
                dirty = true;
            }
        }
    }
    if dirty {
        state[slot] = particle;
    }
    if input.count_lifecycle != 0u {
        if spawned != 0u { atomicAdd(&dropped[3].occupied, spawned); }
        if retired != 0u { atomicAdd(&dropped[3].over_budget, retired); }
    }
}



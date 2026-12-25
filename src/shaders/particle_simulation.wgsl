struct Spawn {
    count: u32,
    cursor: u32,
    sites: array<vec4<u32>, 2>,
}

struct Step {
    emitters: array<Spawn, 3>,
    rain: f32,
    night: f32,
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
    }
    return p;
}

fn raindrop(slot: u32, tick: u32) -> Particle {
    let seed = mix_bits(slot ^ mix_bits(tick) ^ input.seed);
    // Include the camera hysteresis margin and the projected fall below the view.
    let position = mix(input.region.xy + vec2(144.0, 16.0), input.region.zw - 144.0,
        vec2(random(seed, 0u), random(seed, 1u)));
    return Particle(position, input.wind.ground, 84.0 + random(seed, 2u) * 48.0,
        -150.0 - random(seed, 3u) * 60.0, 0.0, 1.0, 0.0, 0.0, RAIN_SIZE, seed,
        vec4(0.56, 0.78, 1.0, 0.78));
}

fn integrate(p: ptr<function, Particle>, style: u32, rain: bool, step: u32) {
    let tick = input.first_tick + step;
    let response = input.wind.effects[min(style, 1u)];
    let flow = target_wind(*p, tick, input.first_tick, input.seed, input.wind, response);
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
    var spawned = 0u;
    var retired = 0u;
    if dirty {
        particle = state[slot];
        particle.position -= input.shift;
        if any(particle.position < input.region.xy) || any(particle.position > input.region.zw) {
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
                if secondary {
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
            // Each reserved slot gets one opportunity per second. All drops
            // reach the ground before their slot comes around again.
            let tick = input.first_tick + step;
            if (local_slot - budget) % 60u == tick % 60u
                && random(slot ^ mix_bits(tick), input.seed) < input.steps[step].rain {
                var drop = raindrop(slot, tick);
                drop.lifetime *= lifetime_multiplier(3u);
                if surface_at(drop.position, true).y != 0.0 {
                    if particle.lifetime > 0.0 { retired += 1u; }
                    particle = drop;
                    spawned += 1u;
                    dirty = true;
                }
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



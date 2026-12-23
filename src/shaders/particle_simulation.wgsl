struct Spawn {
    count: u32,
    cursor: u32,
    sites: array<vec4<u32>, 2>,
}

struct Step {
    emitters: array<Spawn, 3>,
}

struct Input {
    step_count: u32,
    seed: u32,
    first_tick: u32,
    revision: u32,
    @align(16) wind: Wind,
    region: vec4<f32>,
    steps: array<Step, 4>,
}

struct SpawnLosses {
    occupied: atomic<u32>,
    over_budget: atomic<u32>,
}

@group(0) @binding(0) var<storage, read_write> state: array<Particle>;
@group(0) @binding(1) var<storage, read_write> dropped: array<SpawnLosses, 3>;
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
    let second = style != 0u;
    let jitter = vec2(random(seed, 1u), random(seed, 2u)) - 0.5;
    return Particle(
        site.center + jitter * (2.0 * site.radius),
        jitter * 18.0,
        site.height * (0.65 + random(seed, 3u) * 0.35),
        select(-1.5, 4.0, second),
        0.0,
        1.5 + random(seed, 4u) * 2.0,
        random(seed, 5u) * 6.283185,
        (random(seed, 6u) - 0.5) * 4.0,
        select(4.0, 2.0, second),
        seed,
        select(vec4(1.0, 0.36, 0.02, 1.0), vec4(0.05, 0.85, 0.9, 1.0), second),
    );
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
    let budget = select(half_pool, (half_pool + 2u - style) / 2u, effect == 1u);
    let local_slot = select(slot, (slot - half_pool) / 2u, effect == 1u);
    var particle: Particle;
    var dirty = state[slot].lifetime > 0.0;
    if dirty {
        particle = state[slot];
        if any(particle.position < input.region.xy) || any(particle.position > input.region.zw) {
            particle.lifetime = 0.0;
        }
    }
    for (var step = 0u; step < input.step_count; step++) {
        if particle.lifetime > 0.0 {
            particle.age += DT;
            if particle.age >= particle.lifetime {
                particle.lifetime = 0.0;
            } else {
                let response = input.wind.effects[effect];
                let flow = target_wind(particle, input.first_tick + step, input.first_tick, input.seed, input.wind, response);
                particle.velocity += (flow - particle.velocity) * (1.0 - exp(-response.drag * DT));
                particle.position += particle.velocity * DT;
                particle.vertical_velocity = clamp(
                    particle.vertical_velocity - response.gravity * DT,
                    -response.terminal_speed,
                    response.terminal_speed,
                );
                particle.height += particle.vertical_velocity * DT;
                particle.rotation += particle.angular_velocity * DT;
            }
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
                dirty = true;
            }
        }
    }
    if dirty {
        state[slot] = particle;
    }
}



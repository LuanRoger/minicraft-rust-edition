struct Spawn {
    count: u32,
    cursor: u32,
    sequence_low: u32,
    sequence_high: u32,
}

struct Step {
    emitters: array<Spawn, 2>,
}

struct Input {
    step_count: u32,
    seed: u32,
    first_tick: u32,
    @align(16) wind: Wind,
    steps: array<Step, 4>,
}

struct SpawnLosses {
    occupied: atomic<u32>,
    over_budget: atomic<u32>,
}

@group(0) @binding(0) var<storage, read_write> state: array<Particle>;
@group(0) @binding(1) var<storage, read_write> dropped: array<SpawnLosses, 2>;
@group(0) @binding(2) var<uniform> input: Input;

const DT: f32 = 1.0 / 60.0;

fn random(seed: u32, lane: u32) -> f32 {
    return f32(mix_bits(seed ^ lane) >> 8u) * (1.0 / 16777216.0);
}

fn spawn(effect: u32, slot: u32, request: Spawn, offset: u32) -> Particle {
    let low = request.sequence_low + offset;
    let high = request.sequence_high + select(0u, 1u, low < request.sequence_low);
    let seed = mix_bits(mix_bits(input.seed) ^ mix_bits(0x2545f491u + effect)
        ^ mix_bits(low) ^ mix_bits(high ^ 0x6a09e667u) ^ mix_bits(slot ^ 0xbb67ae85u));
    // Fixed demo emitters near world origin; streaming emission belongs to Phase 4.
    let second = effect == 1u;
    let origin = vec2(select(-56.0, 56.0, second), -24.0);
    let jitter = vec2(random(seed, 1u), random(seed, 2u)) - 0.5;
    return Particle(
        origin + jitter * 28.0,
        jitter * 18.0,
        18.0 + random(seed, 3u) * 12.0,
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
    let budget = count / 2u;
    let effect = slot / budget;
    let local_slot = slot % budget;
    var particle: Particle;
    var dirty = state[slot].lifetime > 0.0;
    if dirty {
        particle = state[slot];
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
        let request = input.steps[step].emitters[effect];
        let offset = (local_slot + budget - request.cursor) % budget;
        if offset == 0u && request.count > budget {
            atomicAdd(&dropped[effect].over_budget, request.count - budget);
        }
        if offset < request.count {
            if particle.lifetime > 0.0 {
                atomicAdd(&dropped[effect].occupied, 1u);
            } else {
                particle = spawn(effect, slot, request, offset);
                dirty = true;
            }
        }
    }
    if dirty {
        state[slot] = particle;
    }
}



use super::*;
use crate::rendering::presentation::Grid;

const MEMORY: usize = 96;
const MARGIN: i32 = 32;

#[derive(Default)]
pub(super) struct View {
    pub(super) center: IVec2,
    pub(super) half: IVec2,
}

impl View {
    pub(super) fn excludes(&self, p: IVec2) -> bool {
        (p - self.center).abs().cmple(self.half + MARGIN).all()
    }

    pub(super) fn active(&self, mob: &Mob, feet: DVec2) -> bool {
        mob.pos.distance_squared(feet) <= ACTIVE * ACTIVE || self.excludes(mob.pixel())
    }
}

pub(in crate::player::gameplay) fn view(
    camera: Single<&Transform, With<TerrainCamera>>,
    grid: Grid,
    stream: Res<Stream>,
    mut game: ResMut<Game>,
) {
    game.wild.view = View {
        center: stream.origin_pixels() + camera.translation.xy().round().as_ivec2(),
        half: ((grid.layout().1 + 1) / 2).as_ivec2(),
    };
}

impl Wildlife {
    pub(super) fn sleep(&mut self, layer: Layer, mut mob: Mob) {
        if mob.care.id != 0 {
            self.herd.push((layer, mob));
            return;
        }
        #[cfg(feature = "debug-tools")]
        if mob.test || self.staged {
            return;
        }
        mob.fuse = 0.;
        mob.pursuit = 0.;
        mob.think = 0.;
        #[cfg(feature = "debug-tools")]
        {
            mob.inspected = false;
        }
        if self.sleeping.len() == MEMORY {
            self.sleeping.pop_front();
        }
        self.sleeping.push_back((layer, mob));
    }

    fn residents(&mut self, stream: &Stream, feet: IVec2, radius: f64) {
        let layer = stream.layer;
        for i in (0..self.mobs.len()).rev() {
            let mob = &self.mobs[i];
            if tile_at(stream, mob.pixel()).is_none()
                || (mob.pos.distance(feet.as_dvec2()) > radius + 64.
                    && !self.view.excludes(mob.pixel()))
            {
                let mob = self.mobs.swap_remove(i);
                self.sleep(layer, mob);
            }
        }
        // Dawn must also reach unloaded regions before the next visit.
        if layer == Layer::Surface && self.budgets[1] == 0 {
            self.sleeping
                .retain(|(l, m)| *l != Layer::Surface || m.kind.passive());
        }
        // Restore livestock first. A full wildlife roster cannot displace
        // a managed animal, even in a heavily explored area.
        for i in (0..self.herd.len()).rev() {
            let (home_layer, mob) = &self.herd[i];
            if *home_layer != layer
                || (mob.pos.distance(feet.as_dvec2()) > radius && !self.view.excludes(mob.pixel()))
                || fits_where(stream, mob.pos, |t| mob.kind.walks(t)) != Some(true)
            {
                continue;
            }
            if self.mobs.len() == LIMIT {
                let index = self
                    .mobs
                    .iter()
                    .enumerate()
                    .filter(|(_, m)| m.care.id == 0)
                    .max_by_key(|(_, m)| m.pos.distance_squared(feet.as_dvec2()) as u64)
                    .unwrap()
                    .0;
                let other = self.mobs.swap_remove(index);
                self.sleep(layer, other);
            }
            self.mobs.push(self.herd.swap_remove(i).1);
        }
        for i in (0..self.sleeping.len()).rev() {
            let (home_layer, mob) = &self.sleeping[i];
            if self.mobs.len() < LIMIT
                && *home_layer == layer
                && (mob.pos.distance(feet.as_dvec2()) <= radius || self.view.excludes(mob.pixel()))
                && fits_where(stream, mob.pos, |t| mob.kind.walks(t)) == Some(true)
            {
                self.mobs.push(self.sleeping.remove(i).unwrap().1);
            }
        }
    }

    pub(in crate::player::gameplay) fn populate(
        &mut self,
        stream: &Stream,
        feet: IVec2,
        seed: i32,
        darkness: f64,
    ) {
        let layer = stream.layer;
        let radius = (self.view.half.min_element() as f64 + 140.).clamp(390., 920.);
        let travel = (feet - self.last_scan).as_dvec2();
        self.last_scan = feet;
        let exploring = self.initialized && travel.length() > 8.;
        self.budgets = match layer {
            Layer::Surface => [9, (darkness * 6.).round() as usize],
            Layer::Sky => [0, 8],
            Layer::Iron => [0, 7],
            Layer::Gold => [0, 9],
            Layer::Lava => [0, 10],
            Layer::Dungeon => [0, 12],
        };
        self.residents(stream, feet, radius);
        #[cfg(feature = "debug-tools")]
        if self.controls.disable {
            return;
        }
        let salt = hash(seed as u32 ^ (layer as u32 + 1).wrapping_mul(0x9e3779b9));
        let center = feet.div_euclid(IVec2::splat(TILE * SITE));
        let width = (radius as i32 / (TILE * SITE)) * 2 + 3;
        for class in 0..2 {
            if self.elapsed < self.next[class] {
                continue;
            }
            let passive = class == 0;
            let mut count = self
                .mobs
                .iter()
                .filter(|m| m.kind.passive() == passive)
                .count();
            let budget = self.budgets[class];
            if count >= budget {
                // At dawn, let encounters finish. Scatter departures beyond the camera.
                if !passive
                    && count > budget
                    && layer == Layer::Surface
                    && let Some(i) = self.mobs.iter().position(|m| {
                        !m.kind.passive()
                            && m.pursuit <= 0.
                            && m.fuse <= 0.
                            && !self.view.excludes(m.pixel())
                            && m.pos.distance(feet.as_dvec2()) > 180.
                    })
                {
                    self.mobs.swap_remove(i);
                    self.next[class] = self.elapsed + 4.;
                }
                continue;
            }
            let roll = hash(salt ^ (self.elapsed * 10.) as u32);
            let fullness = count as f64 / budget as f64;
            let interval =
                if passive { 5. } else { 2. } + fullness * 5. + f64::from(roll % 30) / 10.;
            self.next[class] = self.elapsed + if exploring { interval * 0.42 } else { interval };
            let mut remaining = if !self.initialized {
                if passive { 6 } else { 2 }
            } else if passive {
                3
            } else {
                1
            };
            // Permute sites; a fixed scan order biases recruitment to one corner.
            let sites = (width * width) as u32;
            for n in 0..sites.min(128) {
                let index = ((roll % sites + n * 31) % sites) as i32;
                let home = center + IVec2::new(index % width, index / width) - width / 2;
                let roll = hash(salt ^ hash(home.x as u32) ^ hash(home.y as u32).rotate_left(16));
                let Some((kind, rank)) = Kind::habitat(layer, roll, darkness > 0.) else {
                    continue;
                };
                if kind.passive() != passive
                    || self.mobs.iter().any(|m| m.home == home)
                    || self.herd.iter().any(|(l, m)| *l == layer && m.home == home)
                    || self
                        .sleeping
                        .iter()
                        .any(|(l, m)| *l == layer && m.home == home)
                    || self.spent.iter().any(|&(_, l, h)| l == layer && h == home)
                {
                    continue;
                }
                let group = match kind {
                    Kind::Cow | Kind::Sheep => 1 + roll % 3,
                    Kind::Pig => 1 + roll % 2,
                    _ => 1,
                };
                let mut placed = 0;
                for i in 1..=10 {
                    if self.mobs.len() == LIMIT || self.mobs.len() + self.spent.len() >= SITE_BUDGET
                    {
                        return;
                    }
                    let r = hash(roll.wrapping_add(i));
                    let cell = home * SITE + IVec2::new((r & 255) as i32, (r >> 24) as i32) % SITE;
                    let pixel = cell * TILE + 8;
                    let distance = feet.as_dvec2().distance(pixel.as_dvec2());
                    let min = if passive { 72. } else { 136. };
                    if pixel.abs().max_element() > CAMERA_LIMIT as i32
                        || distance < min
                        || distance > radius
                        || ((self.initialized || !passive) && self.view.excludes(pixel))
                        || (exploring && travel.dot((pixel - feet).as_dvec2()) < 0.)
                        || !stream.tile(cell).is_some_and(|t| {
                            t.feature.is_none()
                                && !water(t)
                                && kind.walks(t)
                                && (!passive || t.terrain == Terrain::Grass)
                        })
                        || self.mobs.iter().any(|m| {
                            let gap = if m.home == home {
                                25.
                            } else if passive {
                                104.
                            } else {
                                90.
                            };
                            m.pos.distance_squared(pixel.as_dvec2()) < gap * gap
                        })
                        || stream.near_construction(cell)
                    {
                        continue;
                    }
                    self.mobs.push(Mob::new(kind, rank, home, pixel, r));
                    count += 1;
                    remaining -= 1;
                    placed += 1;
                    if count == budget || remaining == 0 || placed == group {
                        break;
                    }
                }
                if count == budget || remaining == 0 || (self.initialized && placed != 0) {
                    break;
                }
            }
        }
        self.initialized = true;
    }
}

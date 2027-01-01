use super::{Feature, SIDE, Terrain, Tile, landmarks, vegetation::priority};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Layer {
    Sky,
    #[default]
    Surface,
    Iron,
    Gold,
    Lava,
    Dungeon,
}

impl Layer {
    pub const ALL: [Self; 6] = [
        Self::Sky,
        Self::Surface,
        Self::Iron,
        Self::Gold,
        Self::Lava,
        Self::Dungeon,
    ];

    pub fn underground(self) -> bool {
        !matches!(self, Self::Surface | Self::Sky)
    }

    pub fn travel(self, stairs: Feature) -> Option<Self> {
        let index = self as usize;
        match stairs {
            Feature::StairsDown => Self::ALL.get(index + 1).copied(),
            Feature::StairsUp => index.checked_sub(1).map(|i| Self::ALL[i]),
            _ => None,
        }
    }

    pub(super) fn floor(self) -> Terrain {
        match self {
            Self::Surface => Terrain::Grass,
            Self::Sky => Terrain::Cloud,
            Self::Iron | Self::Gold => Terrain::Dirt,
            Self::Lava => Terrain::Ash,
            Self::Dungeon => Terrain::Obsidian,
        }
    }
}

// One jittered chamber per cell. Shared edge crossings form a connected
// backbone: every row runs east-west, every third cell links adjacent rows.
const CELL: i32 = 16;
type Point = (i32, i32);

pub(super) struct Caverns {
    layer: Layer,
    seed: i32,
    region: Point,
    pub(super) stairs: [Option<Point>; 2],
}

impl Caverns {
    pub fn new(
        layer: Layer,
        seed: i32,
        x: i32,
        y: i32,
        ground: impl Fn(i32, i32) -> (f32, Terrain),
    ) -> Self {
        let mut stairs = [None; 2];
        let [up, surface] = if matches!(layer, Layer::Iron | Layer::Sky | Layer::Gold) {
            landmarks::entrances(seed, x, y, ground)
        } else {
            [None; 2]
        };
        if layer == Layer::Sky {
            stairs[1] = up;
        } else if layer == Layer::Iron {
            stairs[0] = surface;
        }
        // Both ends use the shallower layer's choice. Alternate halves to
        // keep consecutive flights apart even if their hash values coincide.
        let flight = |upper: Layer| {
            let (mut a, mut b) = landmarks::candidate(seed ^ (0x4630 + upper as i32), x, y, SIDE);
            a = x * SIDE + 12 + (a - x * SIDE - 12) / 2 + 20 * (upper as i32 % 2);
            if upper == Layer::Iron
                && surface.is_some_and(|(u, v)| (a - u).abs().max((b - v).abs()) < 12)
            {
                b += if b - y * SIDE < 32 { 20 } else { -20 };
            }
            (a, b)
        };
        if let Some(upper) = layer.travel(Feature::StairsUp).filter(|l| l.underground()) {
            stairs[0] = Some(flight(upper));
        }
        if layer.underground() && layer != Layer::Dungeon {
            stairs[1] = Some(flight(layer));
        }
        Self {
            layer,
            seed,
            region: (x, y),
            stairs,
        }
    }

    pub fn terrain_at(
        &self,
        x: i32,
        y: i32,
        ground: impl Fn(i32, i32) -> (f32, Terrain),
    ) -> Terrain {
        let region = (x.div_euclid(SIDE), y.div_euclid(SIDE));
        // Landings end at least four tiles inside their region. The shore
        // sampler can skip recomputing the next region's surface entrances.
        if region == self.region
            || !(4..60).contains(&x.rem_euclid(SIDE))
            || !(4..60).contains(&y.rem_euclid(SIDE))
        {
            return self.tile(x, y).terrain;
        }
        Self::new(self.layer, self.seed, region.0, region.1, ground)
            .tile(x, y)
            .terrain
    }

    pub fn tile(&self, x: i32, y: i32) -> Tile {
        use Layer::*;
        let seed = self.seed ^ (self.layer as i32 * 0x71a3);
        let (i, j) = (x.div_euclid(CELL), y.div_euclid(CELL));
        let (u, v) = (x.rem_euclid(CELL), y.rem_euclid(CELL));
        let hash = priority(seed, i, j);
        let (cx, cy) = (5 + (hash % 6) as i32, 5 + ((hash >> 8) % 6) as i32);
        let dx = u - cx;
        let dy = v - cy;
        let castle = self.layer == Dungeon;
        let link = |row| i.rem_euclid(3) == (priority(seed, i.div_euclid(3), row) % 3) as i32;
        let crossing = |a, b| 2 + (priority(seed ^ 0x7231, a, b) % 12) as i32;
        let east = i + i32::from(dx > 0);
        let north = j + i32::from(dy > 0);
        // Work only in cell-local floats, even millions of tiles from spawn.
        let line = |along: i32, end: i32, across: i32, offset: i32| {
            let t = along as f32 / end as f32;
            let f = if castle {
                if t > 0.5 { 1. } else { 0. }
            } else {
                t
            };
            if castle && (along.abs() - end.abs() / 2).abs() <= 1 {
                (across - across.clamp(offset.min(0), offset.max(0))).abs() as f32
            } else {
                (across as f32 - offset as f32 * f).abs()
            }
        };
        let mut trail = line(
            dx,
            if dx > 0 { 15 - cx } else { -cx },
            dy,
            crossing(east, j) - cy,
        );
        if link(north) || priority(seed ^ 43, i, north) % 5 < 2 {
            trail = trail.min(line(
                dy,
                if dy > 0 { 15 - cy } else { -cy },
                dx,
                crossing(i, north) - cx,
            ));
        }
        let mut stairs = None;
        let mut landing = false;
        for (index, pos) in self.stairs.into_iter().enumerate() {
            let Some((a, b)) = pos else { continue };
            if (x, y) == (a, b) {
                stairs = Some([Feature::StairsUp, Feature::StairsDown][index]);
            }
            if a.div_euclid(CELL) == i && b.div_euclid(CELL) == j {
                let (ex, ey) = (a.rem_euclid(CELL) - cx, b.rem_euclid(CELL) - cy);
                let t =
                    ((dx * ex + dy * ey) as f32 / (ex * ex + ey * ey).max(1) as f32).clamp(0., 1.);
                landing |= (dx as f32 - t * ex as f32).powi(2)
                    + (dy as f32 - t * ey as f32).powi(2)
                    <= 2.5;
            }
        }
        let texture = noise(seed ^ 0x970, x, y, 4);
        let field = noise(seed ^ 0x213, x, y, 9);
        let radius = match self.layer {
            Sky => 2.5 + ((hash >> 24) % 6) as f32,
            Gold => 3.5 + ((hash >> 24) % 5) as f32,
            Dungeon => 3. + ((hash >> 24) % 4) as f32,
            _ => 3. + ((hash >> 24) % 5) as f32,
        };
        let chamber = if castle {
            radius.floor() - dx.abs().max(dy.abs()) as f32
        } else {
            radius
                - ((dx * dx) as f32 + (dy * dy) as f32 * (0.64 + ((hash >> 33) % 9) as f32 * 0.1))
                    .sqrt()
                + 2.8 * texture
                + 2.5 * field
        };
        // The two terminal flights open into a clear dueling ground.
        // The 12-tile stair inset keeps the whole court within its owner.
        let court = matches!(self.layer, Dungeon | Sky)
            && self
                .stairs
                .iter()
                .flatten()
                .any(|&(a, b)| (x - a).abs().max((y - b).abs()) <= 6);
        let dry = landing || court || trail <= 1.55;
        let open = dry
            || chamber >= 0.
            || match self.layer {
                Sky => field + 0.52 * texture > 0.15,
                Dungeon => false,
                _ => trail < 2.4 + 1.8 * texture,
            };
        let floor = self.layer.floor();
        let terrain = if !open {
            if self.layer == Sky {
                Terrain::Void
            } else {
                Terrain::Rock
            }
        } else if !dry
            && field + texture * 0.32
                > match self.layer {
                    Iron => 0.55,
                    Gold => 0.40,
                    Lava => 0.22,
                    Dungeon => 0.47,
                    _ => 2.,
                }
        {
            match self.layer {
                Lava | Dungeon => Terrain::Lava,
                _ if field > 0.64 => Terrain::DeepWater,
                _ => Terrain::ShallowWater,
            }
        } else {
            floor
        };
        let mut feature = stairs;
        if !dry
            && terrain == floor
            && noise(seed ^ 131, x, y, 3) > 0.54
            && texture < 0.36
            && priority(seed ^ 713, x, y) & 7 < 4
        {
            let ore = match self.layer {
                Iron => Feature::IronOre,
                Gold if field < -0.38 => Feature::LapisOre,
                Gold => Feature::GoldOre,
                Lava => Feature::GemOre,
                Dungeon => Feature::ObsidianOre,
                _ => Feature::CloudOre,
            };
            feature = Some(ore);
        }
        let elevation = if matches!(self.layer, Iron | Gold) {
            0.65 - field * 0.46 - texture * 0.11
        } else {
            0.5 + field * 0.17 + texture * 0.08
        };
        Tile {
            terrain,
            feature,
            elevation: (elevation + if !open { 0.23 } else { 0. }).clamp(0., 1.),
        }
    }
}

fn noise(seed: i32, x: i32, y: i32, size: i32) -> f32 {
    let (a, b) = (x.div_euclid(size), y.div_euclid(size));
    let lerp = |v: i32, l: f32, r: f32| {
        let t = v.rem_euclid(size) as f32 / size as f32;
        l + t * t * (3. - 2. * t) * (r - l)
    };
    let at = |u, v| (priority(seed, u, v) >> 40) as f32 / 8388608. - 1.;
    let row = |v| lerp(x, at(a, v), at(a + 1, v));
    lerp(y, row(b), row(b + 1))
}

use super::*;

// RGB: local normal (+X right, +Y up, +Z out). Alpha: receiver height
// in world pixels. Zero height leaves the underlying terrain untouched.
pub(super) struct Atlas(Vec<u8>);

impl Atlas {
    pub(super) fn new() -> Self {
        Self([128, 128, 255, 0].repeat(usize::from(ATLAS_LAYERS) * (HALF * HALF) as usize))
    }

    fn stamp(&mut self, first: u16, sprite: &RgbaImage, sample: impl Fn(Vec2) -> (Vec3, f32)) {
        let center = Vec2::new(sprite.width() as f32, sprite.height() as f32) * 0.5;
        for (x, y, pixel) in sprite.enumerate_pixels() {
            // Extend normals across a one-texel apron, never receiver coverage.
            let (sx, sy) = if pixel[3] != 0 {
                (x, y)
            } else if let Some(neighbor) = [
                (x.saturating_sub(1), y),
                (x + 1, y),
                (x, y.saturating_sub(1)),
                (x, y + 1),
            ]
            .into_iter()
            .find(|&(u, v)| sprite.get_pixel_checked(u, v).is_some_and(|p| p[3] != 0))
            {
                neighbor
            } else {
                continue;
            };
            let layer = u32::from(first) + (y / HALF) * (sprite.width() / HALF) + x / HALF;
            let index = ((layer * HALF + y % HALF) * HALF + x % HALF) as usize * 4;
            let p = (Vec2::new(sx as f32, sy as f32) + 0.5 - center) * Vec2::new(1., -1.);
            let (normal, height) = sample(p);
            let [r, g, b] = normal
                .normalize()
                .to_array()
                .map(|n| ((n + 1.) * 127.5).round() as u8);
            let coverage = if pixel[3] == 0 {
                0
            } else {
                height.round() as u8
            };
            self.0[index..index + 4].copy_from_slice(&[r, g, b, coverage]);
        }
    }

    pub(super) fn rock(&mut self, first: u16, sprite: &RgbaImage) {
        // A broad flat top with hand-shaped bevels on exposed edges only.
        self.stamp(first, sprite, |p| {
            let edge = if first == ROCK + 4 {
                p.signum() * ((p.abs() - Vec2::splat(6.)) / 4.).clamp(Vec2::ZERO, Vec2::ONE)
            } else {
                Vec2::ZERO
            };
            (edge.extend(1.), ROCK_HEIGHT - 5. * edge.abs().max_element())
        });
    }

    pub(super) fn sand_border(&mut self, sprite: &RgbaImage) {
        // Ground uses the slope, leaving the blue channel free for the
        // unfiltered sand/grass material boundary behind the baked pixels.
        for (x, y, pixel) in sprite.enumerate_pixels() {
            let layer = y / HALF * 3 + x / HALF;
            if layer < 4 {
                let index = (((u32::from(SAND_ON_GRASS) + layer) * HALF + y % HALF) * HALF
                    + x % HALF) as usize;
                self.0[index * 4 + 2] = pixel[3];
            }
        }
    }

    pub(super) fn landmark(&mut self, first: u16, sprite: &RgbaImage, height: f32) {
        self.stamp(first, sprite, |_| (Vec3::Z, height));
    }

    pub(super) fn plant(&mut self, plant: Plant, sprite: &RgbaImage) {
        self.stamp(plant_layer(plant), sprite, |p| match plant {
            Plant::Oak | Plant::Birch | Plant::Spruce => {
                if p.y < -4. {
                    return (Vec3::new(p.x / 3., 0., 1.), 2. + 4. * (p.y + 7.5));
                }
                // Differentiate a shallow dome across the entire canopy,
                // before splitting into quadrants. Keep its base elevated.
                let height = |q: Vec2| TREE_HEIGHT - q.length_squared() / 12.;
                let gradient = Vec2::new(
                    height(p + Vec2::X) - height(p - Vec2::X),
                    height(p + Vec2::Y) - height(p - Vec2::Y),
                ) * 0.5;
                ((-gradient).extend(1.), height(p))
            }
            Plant::Fern => (Vec3::new(p.x.signum() * 0.5, p.y / 14., 1.), 5.),
            Plant::Cactus => {
                // Round the crown, preserve the thin lateral spines and foot.
                let side = if p.x.abs() > 5. {
                    p.x.signum() * 1.6
                } else {
                    p.x / 3.2
                };
                let cap = (p.y - 4.).max(0.) / 2.5;
                let z = 2. + (p.y + 7.5) * 2.;
                (Vec3::new(side, cap, 1.), z)
            }
            Plant::Daisy | Plant::Poppy => (Vec3::Z, 3.),
        });
    }

    pub(super) fn image(self) -> Image {
        Image::new(
            Extent3d {
                width: HALF,
                height: HALF,
                depth_or_array_layers: u32::from(ATLAS_LAYERS),
            },
            TextureDimension::D2,
            self.0,
            TextureFormat::Rgba8Unorm,
            RenderAssetUsages::RENDER_WORLD,
        )
    }
}

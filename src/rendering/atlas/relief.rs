use super::*;

// RGB: local normal (+X right, +Y up, +Z out). Alpha: receiver height
// in world pixels. Zero height leaves the underlying terrain untouched.
pub(super) struct Atlas(Vec<u8>);

impl Atlas {
    pub(super) fn new() -> Self {
        Self(vec![
            0;
            usize::from(ATLAS_LAYERS) * (HALF * HALF * 4) as usize
        ])
    }

    fn stamp(&mut self, first: u16, sprite: &RgbaImage, sample: impl Fn(Vec2) -> (Vec3, f32)) {
        let center = Vec2::new(sprite.width() as f32, sprite.height() as f32) * 0.5;
        for (x, y, pixel) in sprite.enumerate_pixels() {
            if pixel[3] == 0 {
                continue;
            }
            let layer = u32::from(first) + (y / HALF) * (sprite.width() / HALF) + x / HALF;
            let index = ((layer * HALF + y % HALF) * HALF + x % HALF) as usize * 4;
            let p = (Vec2::new(x as f32, y as f32) + 0.5 - center) * Vec2::new(1., -1.);
            let (normal, height) = sample(p);
            let [r, g, b] = normal
                .normalize()
                .to_array()
                .map(|n| ((n + 1.) * 127.5).round() as u8);
            self.0[index..index + 4].copy_from_slice(&[r, g, b, height.round() as u8]);
        }
    }

    pub(super) fn rock(&mut self, first: u16, sprite: &RgbaImage) {
        // A broad flat top with hand-shaped bevels on exposed edges only.
        self.stamp(first, sprite, |p| {
            let edge = if first == ROCK + 4 {
                p.signum() * ((p.abs() - Vec2::splat(7.)) / 4.).clamp(Vec2::ZERO, Vec2::ONE)
            } else {
                Vec2::ZERO
            };
            (edge.extend(1.), ROCK_HEIGHT - 5. * edge.abs().max_element())
        });
    }

    pub(super) fn plant(&mut self, plant: Plant, sprite: &RgbaImage) {
        self.stamp(plant_layer(plant), sprite, |p| match plant {
            Plant::Oak | Plant::Birch | Plant::Spruce => {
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
            Plant::Cactus => (Vec3::new(p.x / 7., 0., 1.), TREE_HEIGHT),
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

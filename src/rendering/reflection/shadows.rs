pub(crate) mod assets;
pub(super) mod gpu;
use assets::{ASSETS, COUNT, Definition};
#[cfg(feature = "debug-tools")]
pub(super) const MASK_BYTES: u32 = (assets::SIDE * assets::SIDE * assets::MASKS * 2) as u32;

use crate::lighting::{CelestialLight, Sky};
use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{
        Extent3d, ShaderType, TextureDimension, TextureFormat, TextureUsages,
    },
};

#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Mode {
    Off,
    #[default]
    Projected,
}

#[derive(Resource, Clone, Copy, PartialEq)]
pub(crate) struct Settings {
    pub mode: Mode,
    pub projection: bool,
    pub contacts: bool,
    pub occlusion: bool,
    pub height: f32,
    pub length: f32,
    pub opacity: f32,
    pub width: f32,
    pub pivot: f32,
    pub horizon: f32,
    pub minimum: f32,
    pub softness: f32,
    pub cutoff: f32,
    pub contact: f32,
    pub proximity: f32,
    pub radius: f32,
    pub definitions: [Definition; COUNT],
    pub view: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            mode: Mode::Projected,
            projection: true,
            contacts: true,
            occlusion: true,
            height: 1.55,
            length: 1.,
            opacity: 1.,
            width: 1.,
            pivot: 0.,
            horizon: 0.15,
            minimum: 0.,
            softness: 1.25,
            cutoff: 0.5,
            contact: 1.6,
            proximity: 0.72,
            radius: 1.2,
            definitions: ASSETS.definitions,
            view: 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_projection_uses_requested_height() {
        let settings = Settings::default();
        assert_eq!(settings.mode, Mode::Projected);
        assert_eq!(settings.height, 1.55);
        assert_eq!(settings.length, 1.0);
    }

    #[test]
    fn horizon_fade_and_caster_caps_are_bounded() {
        let settings = Settings::default();
        for definition in settings.definitions {
            assert!(definition.reach > 0.);
        }
        assert_eq!(settings.definitions[3].reach, 20.);
        let mut previous = 0.;
        for degrees in -5..=90 {
            let (z, x) = (degrees as f32).to_radians().sin_cos();
            let mut sun = Sky::default().sun;
            sun.direction = Vec3::new(x, 0., z);
            let weight = source(sun, true, settings.horizon).w;
            assert!(weight >= previous && weight <= 1.);
            if degrees <= 0 {
                assert_eq!(weight, 0.);
            }
            previous = weight;
        }
        assert_eq!(previous, 1.);
    }
}

#[derive(Clone, Default)]
pub(crate) struct Frame {
    pub(super) actors: Vec<Vec4>,
    pub target: Option<Handle<Image>>,
    pub mode: Mode,
    pub size: UVec2,
    pub params: Params,
    pub(super) view: u32,
}

#[derive(Clone, Copy, Default, ShaderType, PartialEq)]
pub(crate) struct Shape {
    pub pivot_height: Vec4,
    pub footprint: Vec4,
}

#[derive(Clone, Copy, Default, ShaderType)]
pub(crate) struct Params {
    pub sun: Vec4,
    pub moon: Vec4,
    pub origin_size: IVec4,
    pub settings: Vec4,
    pub options: Vec4,
    pub shapes: [Shape; COUNT],
    pub wind: Vec4,
    pub player: Vec4,
    pub tool: IVec4,
    pub scattering: u32,
}

impl Frame {
    // Returns whether material handles need updating.
    pub(super) fn update(
        &mut self,
        images: &mut Assets<Image>,
        settings: Settings,
        (sky, directional): (&Sky, bool),
        (view, camera): (UVec2, IVec2),
    ) -> bool {
        self.mode = settings.mode;
        self.view = if self.mode == Mode::Off {
            0
        } else {
            settings.view
        };
        let cell = 1;
        let off = self.mode == Mode::Off;
        let size = if off || view.min_element() == 0 {
            UVec2::ZERO
        } else {
            view.map(|n| (n + cell - 1).div_ceil(cell))
        };
        let unit = IVec2::splat(cell as i32);
        let origin =
            crate::rendering::presentation::view_origin(camera, view).div_euclid(unit) * unit;
        let shapes = settings.definitions.map(|def| {
            let pivot = (def.pivot + Vec2::Y * settings.pivot).clamp(Vec2::splat(0.05), Vec2::ONE);
            Shape {
                pivot_height: Vec4::new(
                    pivot.x,
                    pivot.y,
                    def.height * settings.height,
                    (def.reach * settings.length).max(0.01),
                ),
                footprint: Vec4::new(
                    def.footprint.x * settings.radius,
                    def.footprint.y * settings.radius,
                    (def.contact * settings.contact).min(1.) * f32::from(settings.contacts),
                    def.opacity * settings.opacity,
                ),
            }
        });
        let directional = directional && settings.projection;
        let reach = shapes.iter().map(|s| s.pivot_height.w).fold(0., f32::max);
        self.params = Params {
            sun: source(sky.sun, directional, settings.horizon),
            moon: source(sky.moon, directional, settings.horizon) * Vec4::new(1., 1., 1., 0.65),
            origin_size: IVec4::new(origin.x, origin.y, size.x as i32, size.y as i32),
            settings: Vec4::new(cell as f32, reach, settings.softness, settings.minimum),
            options: Vec4::new(
                settings.width,
                settings.cutoff,
                settings.proximity * f32::from(settings.occlusion),
                self.view as f32,
            ),
            shapes,
            player: Vec4::ZERO,
            tool: IVec4::ZERO,
            wind: Vec4::ZERO,
            scattering: 0,
        };
        if size == self.size {
            return false;
        }
        self.size = size;
        self.target = (size != UVec2::ZERO).then(|| {
            let mut image = Image::new_uninit(
                Extent3d {
                    width: size.x,
                    height: size.y,
                    depth_or_array_layers: 1,
                },
                TextureDimension::D2,
                TextureFormat::Rgba8Unorm,
                RenderAssetUsages::RENDER_WORLD,
            );
            image.texture_descriptor.usage =
                TextureUsages::TEXTURE_BINDING | TextureUsages::RENDER_ATTACHMENT;
            images.add(image)
        });
        true
    }

    pub(super) fn distance(&self) -> f32 {
        if self.target.is_some() {
            self.params.settings.y + 32.
        } else {
            0.
        }
    }

    pub(crate) fn binding(&self) -> Vec4 {
        let cell = if self.target.is_some() {
            self.params.settings.x
        } else {
            0.
        };
        Vec4::new(
            self.params.origin_size.x as f32,
            self.params.origin_size.y as f32,
            cell,
            self.view as f32,
        )
    }
}

fn source(light: CelestialLight, directional: bool, horizon: f32) -> Vec4 {
    let t = ((light.direction.z - 0.02) / (horizon - 0.02)).clamp(0., 1.);
    let weight = if directional && light.intensity > 0.0 {
        t * t * (3. - 2. * t)
    } else {
        0.
    };
    light.direction.extend(weight)
}

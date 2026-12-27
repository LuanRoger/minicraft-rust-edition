use crate::lighting::Clouds;
use bevy::{prelude::*, render::render_resource::ShaderType};

#[derive(Clone, Copy, Default, ShaderType)]
pub(crate) struct EffectWind {
    pub drag: f32,
    pub turbulence: f32,
    pub gravity: f32,
    pub terminal_speed: f32,
}

#[derive(Resource)]
pub(crate) struct WindSettings {
    pub ground_scale: f32,
    pub altitude_gain: f32,
    pub gust: f32,
    pub effects: [EffectWind; 2],
}

impl Default for WindSettings {
    fn default() -> Self {
        Self {
            ground_scale: 0.65,
            altitude_gain: 0.6,
            gust: 0.45,
            effects: [
                EffectWind {
                    drag: 2.0,
                    turbulence: 12.0,
                    gravity: 4.0,
                    terminal_speed: 10.0,
                },
                EffectWind {
                    drag: 1.1,
                    turbulence: 21.0,
                    gravity: 0.5,
                    terminal_speed: 6.0,
                },
            ],
        }
    }
}

#[derive(Clone, Copy, Default, ShaderType)]
pub(super) struct Wind {
    pub(super) ground: Vec2,
    altitude_gain: f32,
    gust: f32,
    effects: [EffectWind; 2],
}

impl WindSettings {
    pub(super) fn sample(&self, clouds: &Clouds) -> Wind {
        Wind {
            ground: (clouds.wind_velocity().as_vec2() * self.ground_scale).clamp_length_max(20.0),
            altitude_gain: self.altitude_gain,
            gust: self.gust,
            effects: self.effects.map(|mut effect| {
                if !clouds.wind_enabled {
                    effect.turbulence = 0.;
                }
                effect
            }),
        }
    }
}

use bevy::{math::DVec2, prelude::*};

#[derive(Clone, Copy, Default, PartialEq)]
#[repr(u8)]
pub(crate) enum CloudView {
    #[default]
    Composite,
    #[cfg(feature = "debug-tools")]
    Density,
    #[cfg(feature = "debug-tools")]
    SolarTransmission,
}

#[derive(Resource, Clone, Copy, PartialEq)]
pub(crate) struct Clouds {
    pub enabled: bool,
    pub paused: bool,
    pub coverage: f32,
    pub contrast: f32,
    pub scale: f32,
    pub softness: f32,
    pub altitude: f32,
    pub solar_strength: f32,
    pub lunar_strength: f32,
    pub wind_speed: f32,
    pub wind_angle: f32,
    pub view: CloudView,
    displacement: DVec2,
    pub(crate) origin: IVec2,
}

impl Default for Clouds {
    fn default() -> Self {
        Self {
            enabled: true,
            paused: false,
            coverage: 0.48,
            contrast: 1.0,
            scale: 384.0,
            softness: 0.12,
            altitude: 192.0,
            solar_strength: 0.36,
            lunar_strength: 0.12,
            wind_speed: 7.0,
            wind_angle: 25.0,
            view: CloudView::Composite,
            displacement: DVec2::ZERO,
            origin: IVec2::ZERO,
        }
    }
}

impl Clouds {
    pub(crate) fn wind_velocity(&self) -> DVec2 {
        DVec2::from_angle(f64::from(self.wind_angle).to_radians()) * f64::from(self.wind_speed)
    }

    pub(super) fn advance(&mut self, seconds: f64) {
        if !self.paused {
            self.displacement += self.wind_velocity() * seconds;
        }
    }

    pub(super) fn texels(&self) -> [Vec4; 3] {
        // Keep the uploaded offset precise on long runs. The shader wraps
        // the noise lattice at the same period, including the second octave.
        const PERIOD: f64 = 4096.0;
        let offset = ((self.displacement - self.origin.as_dvec2()) / f64::from(self.scale))
            .rem_euclid(DVec2::splat(PERIOD));
        let enabled = f32::from(self.enabled);
        [
            Vec4::new(
                offset.x as f32,
                offset.y as f32,
                self.scale.recip(),
                self.altitude,
            ),
            Vec4::new(
                self.coverage,
                self.contrast,
                self.softness,
                self.view as u8 as f32,
            ),
            Vec4::new(
                self.solar_strength * enabled,
                self.lunar_strength * enabled,
                enabled,
                0.0,
            ),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wind_edits_and_pause_preserve_cloud_displacement() {
        let mut clouds = Clouds {
            wind_angle: 0.0,
            wind_speed: 4.0,
            ..default()
        };
        clouds.advance(10.0);
        clouds.wind_angle = 90.0;
        clouds.wind_speed = 8.0;
        assert_eq!(clouds.displacement, DVec2::new(40.0, 0.0));
        clouds.advance(2.0);
        assert!(
            clouds
                .displacement
                .abs_diff_eq(DVec2::new(40.0, 16.0), 1e-10)
        );
        clouds.paused = true;
        clouds.advance(100.0);
        assert!(
            clouds
                .displacement
                .abs_diff_eq(DVec2::new(40.0, 16.0), 1e-10)
        );
        clouds.enabled = false;
        assert_eq!(clouds.texels()[2], Vec4::ZERO);
    }
}

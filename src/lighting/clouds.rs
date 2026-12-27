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
    pub wind_enabled: bool,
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
    pub(super) displacement: DVec2,
    pub(crate) origin: IVec2,
}

impl Default for Clouds {
    fn default() -> Self {
        Self {
            enabled: true,
            wind_enabled: true,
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
    pub(crate) fn wave_offsets(&self, waves: [Vec4; 3], wind: bool) -> [Vec4; 2] {
        let origin = self.origin.as_dvec2();
        let phase = |k: Vec2| origin.dot(k.as_dvec2()).rem_euclid(std::f64::consts::TAU) as f32;
        let [a, b, c] = waves.map(|w| phase(w.xy()));
        // Both 9 and 27 divide the period. The lattice wraps at 256 cells.
        let offset = self.origin.rem_euclid(IVec2::splat(27 * 256)).as_vec2();
        let drift = if wind {
            (self.displacement * 0.12)
                .rem_euclid(DVec2::splat(27. * 256.))
                .as_vec2()
        } else {
            Vec2::ZERO
        };
        [
            Vec4::new(a, b, c, phase(Vec2::new(0.094, 0.133))),
            Vec4::new(offset.x, offset.y, drift.x, drift.y),
        ]
    }

    // Reduce the integrated wave phases in f64 before uploading camera-local data.
    pub(crate) fn gust(&self) -> Vec4 {
        let local = self.origin.as_dvec2() - self.displacement * 3.5;
        let phase = |axis: DVec2| local.dot(axis).rem_euclid(1.) as f32;
        let velocity = self.wind_velocity().as_vec2();
        Vec4::new(
            phase(DVec2::new(1. / 320., 1. / 512.)),
            phase(DVec2::new(-1. / 448., 1. / 256.)),
            velocity.x,
            velocity.y,
        )
    }

    pub(crate) fn wind_velocity(&self) -> DVec2 {
        if !self.wind_enabled {
            return DVec2::ZERO;
        }
        DVec2::from_angle(f64::from(self.wind_angle).to_radians()) * f64::from(self.wind_speed)
    }

    pub(super) fn mist_offset(&self) -> Vec2 {
        // Keep sub-pixel motion when the floating origin moves by whole chunks.
        ((self.origin.as_dvec2() - self.displacement * 0.24) / 128.)
            .rem_euclid(DVec2::splat(4096.))
            .as_vec2()
    }

    pub(super) fn advance(&mut self, seconds: f64) {
        if !self.paused {
            self.displacement += self.wind_velocity() * seconds;
        }
    }

    pub(crate) fn texels(&self) -> [Vec4; 3] {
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

#[test]
fn mist_phase_survives_signed_rebases_and_wind_toggles() {
    let mut clouds = Clouds::default();
    clouds.advance(90.);
    let start = clouds.mist_offset();
    clouds.wind_enabled = false;
    clouds.advance(100.);
    assert_eq!(clouds.mist_offset(), start);
    assert_eq!(clouds.gust().zw(), Vec2::ZERO);
    for delta in [IVec2::new(-5120, 5120), IVec2::splat(999_990 * 1024)] {
        clouds.origin = delta;
        let phase = clouds.mist_offset() - (delta / 128).rem_euclid(IVec2::splat(4096)).as_vec2();
        let error = (phase - start + 2048.).rem_euclid(Vec2::splat(4096.)) - 2048.;
        assert!(error.abs().max_element() < 0.001);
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

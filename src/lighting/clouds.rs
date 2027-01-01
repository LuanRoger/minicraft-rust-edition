use crate::save::CloudsSave;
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

impl Clouds {
    pub(crate) fn save_state(&self) -> CloudsSave {
        CloudsSave {
            wind_angle: self.wind_angle,
            displacement: self.displacement.to_array(),
        }
    }

    pub(crate) fn restore_state(&mut self, save: &CloudsSave) {
        self.wind_angle = save.wind_angle;
        self.displacement = DVec2::from_array(save.displacement);
        self.paused = false;
        self.enabled = true;
        self.wind_enabled = true;
    }

    pub(crate) fn validate_save(save: &CloudsSave) -> Result<(), String> {
        if !save.wind_angle.is_finite()
            || !save
                .displacement
                .iter()
                .all(|v| v.is_finite() && v.abs() <= 1e12)
        {
            return Err("invalid cloud state".into());
        }
        Ok(())
    }
}

impl Default for Clouds {
    fn default() -> Self {
        Self {
            enabled: true,
            wind_enabled: true,
            paused: false,
            coverage: 0.20,
            contrast: 1.0,
            scale: 144.0,
            softness: 0.22,
            altitude: 161.0,
            solar_strength: 0.88,
            lunar_strength: 0.32,
            wind_speed: 7.0,
            wind_angle: 25.0,
            view: CloudView::Composite,
            displacement: DVec2::ZERO,
            origin: IVec2::ZERO,
        }
    }
}

impl Clouds {
    pub(super) fn sky_planes(&self, camera: Vec2) -> Vec4 {
        // Screen offset + projected global camera - wind. Wrap before narrowing
        // to preserve fractional wind even at the signed world limits.
        let camera = camera.as_dvec2();
        let global = self.origin.as_dvec2() + camera;
        let plane = |parallax: f64, drift: f64, scale: f64| {
            ((global * parallax - self.displacement * drift)
                .rem_euclid(DVec2::splat(scale * 4096.))
                - camera)
                .as_vec2()
        };
        (plane(0.5, 0.75, 64.), plane(0.1875, 0.25, 32.)).into()
    }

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
        // the noise lattice at the same period for every octave.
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
fn sky_planes_track_camera_and_wind_across_signed_rebases() {
    for sign in [-1, 1] {
        let mut clouds = Clouds {
            origin: IVec2::new(999_980, -999_980) * (1024 * sign),
            displacement: DVec2::new(1234567.25, -345678.5),
            ..default()
        };
        let camera = Vec2::new(2048., -512.);
        let start = clouds.sky_planes(camera);
        let shift = IVec2::new(3, -2) * (1024 * sign);
        clouds.origin += shift;
        let local = camera - shift.as_vec2();
        let after = clouds.sky_planes(local);
        let delta = after - start - Vec4::from((shift.as_vec2(), shift.as_vec2()));
        assert!(delta.abs().max_element() < 0.02);
        let moved = clouds.sky_planes(local + Vec2::splat(16.)) - after + 16.;
        assert_eq!(moved, Vec4::new(8., 8., 3., 3.));
        clouds.displacement += 4.;
        assert_eq!(
            clouds.sky_planes(local) - after,
            Vec4::new(-3., -3., -1., -1.)
        );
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

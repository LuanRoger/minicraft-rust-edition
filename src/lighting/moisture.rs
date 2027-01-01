use super::weather::{Conditions, HZ};
use crate::save::SoilSave;
use bevy::prelude::*;

// Under a shared front, every tile with the same material, interception
// and depression capacity has the same history, including unloaded tiles.
pub(super) const PROFILES: usize = 12;
const DT: f32 = 0.1;
const CAPACITIES: [f32; 3] = [0.28, 0.56, 0.92];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Soil {
    // X is moisture. YZW hold pool depths in the three depression classes.
    water: [Vec4; PROFILES],
    visible: [u8; PROFILES],
}

impl Soil {
    pub(super) fn save_state(&self) -> SoilSave {
        SoilSave {
            water: self.water.iter().map(|v| v.to_array()).collect(),
            visible: self.visible.to_vec(),
        }
    }

    pub(super) fn restore_state(&mut self, save: &SoilSave) {
        for (slot, water) in self.water.iter_mut().zip(&save.water) {
            *slot = Vec4::from_array(*water);
        }
        for (slot, visible) in self.visible.iter_mut().zip(&save.visible) {
            *slot = *visible;
        }
    }

    pub(super) fn validate_save(save: &SoilSave) -> Result<(), String> {
        if save.water.len() != PROFILES || save.visible.len() != PROFILES {
            return Err("invalid soil profile count".into());
        }
        if save
            .water
            .iter()
            .flatten()
            .any(|value| !value.is_finite() || value.abs() > 1_000_000.)
        {
            return Err("invalid soil moisture".into());
        }
        if save.visible.iter().any(|&mask| mask > 7) {
            return Err("invalid soil visibility mask".into());
        }
        Ok(())
    }

    pub(super) fn advance(&mut self, tick: u64, weather: Conditions, sun: f32) {
        if !tick.is_multiple_of(u64::from(HZ / 10)) {
            return;
        }
        let drying = (1. - weather.humidity)
            * (1. + sun.max(0.) * (1. - weather.coverage) + weather.wind / 38.);
        for (i, state) in self.water.iter_mut().enumerate() {
            let (absorption, evaporation) = [(0.24, 0.024), (0.095, 0.017), (0.16, 0.043)][i / 4];
            let rain = weather.rain * [1., 0.82, 0.6, 0.27][i % 4];
            let a = absorption * rain;
            let b = evaporation * drying;
            let k = a + b;
            if k > 1e-7 {
                let equilibrium = a / k;
                state.x = equilibrium + (state.x - equilibrium) * (-k * DT).exp();
            }
            let surplus = rain * (state.x - 0.74).max(0.) * 0.48;
            for (j, capacity) in CAPACITIES.into_iter().enumerate() {
                let depth = &mut state[j + 1];
                *depth = (*depth + (surplus - 0.012 - b * 0.52) * DT).clamp(0., capacity);
                if *depth > 0.12 {
                    self.visible[i] |= 1 << j;
                } else if *depth < 0.045 {
                    self.visible[i] &= !(1 << j);
                }
            }
        }
    }

    pub(super) fn texels(&self) -> [Vec4; PROFILES] {
        let mut result = self.water;
        for (v, mask) in result.iter_mut().zip(self.visible) {
            for j in 0..3 {
                if mask & (1 << j) == 0 {
                    v[j + 1] = 0.;
                }
            }
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interception_saturation_hysteresis_and_drainage() {
        let mut soil = Soil::default();
        let mut weather = Conditions {
            coverage: 1.,
            thickness: 1.,
            wind: 0.,
            rain: 1.,
            humidity: 1.,
        };
        for tick in 1..=5 * HZ {
            soil.advance(tick.into(), weather, 1.);
        }
        assert!(soil.water[0].x > soil.water[4].x);
        assert!(soil.water[4].x > soil.water[7].x);
        assert_eq!(soil.texels()[0].yzw(), Vec3::ZERO);
        for tick in 5 * HZ + 1..=40 * HZ {
            soil.advance(tick.into(), weather, 1.);
        }
        assert_eq!(soil.texels()[0].yzw().to_array(), CAPACITIES);
        weather.rain = 0.;
        weather.humidity = 0.35;
        weather.coverage = 0.2;
        let mut draining = false;
        for tick in 1..=240 * HZ {
            soil.advance(tick.into(), weather, 1.);
            draining |= (0.045..0.12).contains(&soil.texels()[0].w);
        }
        assert!(draining);
        assert!(
            soil.texels()
                .iter()
                .all(|v| v.x < 0.01 && v.yzw() == Vec3::ZERO)
        );
    }
}

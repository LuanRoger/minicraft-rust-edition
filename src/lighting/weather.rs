use super::{Clouds, Sky, moisture::Soil, smoothstep};
use crate::save::{ConditionsSave, FrontSave, WeatherSave};
use bevy::prelude::*;
use std::{
    hash::{BuildHasher, DefaultHasher, Hash, Hasher, RandomState},
    time::Duration,
};

pub(crate) const HZ: u32 = 60;
pub(crate) const STEPS: usize = 4;
const DT: f32 = 1. / HZ as f32;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Conditions {
    pub coverage: f32,
    pub thickness: f32,
    pub wind: f32,
    pub rain: f32,
    pub humidity: f32,
}

impl Conditions {
    const CLEAR: Self = Self {
        coverage: 0.20,
        thickness: 0.88,
        wind: 7.,
        rain: 0.,
        humidity: 0.35,
    };

    fn from_moisture(moisture: f32) -> Self {
        Self {
            coverage: Self::CLEAR.coverage + 0.75 * moisture,
            thickness: Self::CLEAR.thickness + 0.10 * moisture,
            wind: Self::CLEAR.wind + 16. * moisture * moisture,
            rain: smoothstep(0.79, 0.99, moisture),
            humidity: Self::CLEAR.humidity + 0.62 * moisture,
        }
    }

    #[cfg(feature = "debug-tools")]
    fn storm(seconds: f32) -> Self {
        let ramp = |from, to| smoothstep(from, to, seconds);
        let front = ramp(10., 25.) - ramp(65., 89.);
        let wind = ramp(10., 25.) - ramp(55., 84.);
        Self {
            coverage: 0.20 + 0.65 * front + 0.10 * (ramp(25., 35.) - ramp(55., 65.)),
            thickness: Self::CLEAR.thickness + 0.10 * (ramp(22., 34.) - ramp(65., 84.)),
            wind: 7. + 16. * wind,
            rain: 0.27 * ramp(25., 32.) + 0.73 * ramp(32., 36.) - ramp(55., 64.),
            humidity: 0.35 + 0.62 * (ramp(16., 40.) - ramp(73., 110.)),
        }
    }

    fn follow(&mut self, target: Self) {
        let approach = |value: &mut f32, goal: f32, tau: f32| {
            *value += (goal - *value) * (1. - (-DT / tau).exp());
            if (*value - goal).abs() < 0.0001 {
                *value = goal;
            }
        };
        approach(&mut self.coverage, target.coverage, 1.15);
        approach(&mut self.thickness, target.thickness, 1.4);
        approach(&mut self.wind, target.wind, 0.9);
        approach(&mut self.rain, target.rain, 0.42);
        approach(&mut self.humidity, target.humidity, 2.);
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Front {
    start: u64,
    end: u64,
    from: f32,
    to: f32,
}

impl Front {
    fn new(seed: u64, tick: u64, from: f32) -> Self {
        let mut random = DefaultHasher::new();
        (seed, tick).hash(&mut random);
        let bits = random.finish();
        let seconds = 25 + (bits as u32 % 66) as u64;
        let to = (bits >> 40) as f32 / 16_777_216.;
        Self {
            start: tick,
            end: tick + seconds * u64::from(HZ),
            from,
            to,
        }
    }

    fn conditions(&mut self, seed: u64, tick: u64) -> Conditions {
        if tick >= self.end {
            *self = Self::new(seed, tick, self.to);
        }
        let progress = (tick - self.start) as f32 / (self.end - self.start) as f32;
        // Cloud cover builds before rain starts; fronts roll through without jumping.
        Conditions::from_moisture(self.from + (self.to - self.from) * smoothstep(0., 1., progress))
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Natural(Front),
    Manual,
    #[cfg(feature = "debug-tools")]
    TestStorm,
}

#[derive(Resource, Clone, Copy, PartialEq)]
pub(crate) struct Weather {
    seed: u64,
    mode: Mode,
    pub paused: bool,
    pub step: bool,
    pub tick: u64,
    remainder: u128,
    pub target: Conditions,
    pub current: Conditions,
    pub sway: bool,
    pub wave_wind: bool,
    pub moisture: bool,
    pub pools: bool,
    pub mist: bool,
    pub scattering: bool,
    pub(super) soil: Soil,
    pub samples: [Sample; STEPS],
    pub steps: usize,
}

impl Default for Weather {
    fn default() -> Self {
        Self::with_seed(RandomState::new().hash_one("overworld weather"))
    }
}

impl Weather {
    pub(crate) fn save_state(&self) -> WeatherSave {
        WeatherSave {
            seed: self.seed,
            tick: self.tick,
            remainder: self.remainder as u64,
            front: match self.mode {
                Mode::Natural(front) => Some(FrontSave {
                    start: front.start,
                    end: front.end,
                    from: front.from,
                    to: front.to,
                }),
                Mode::Manual => None,
                #[cfg(feature = "debug-tools")]
                Mode::TestStorm => None,
            },
            current: ConditionsSave::from(self.current),
            target: ConditionsSave::from(self.target),
            sway: self.sway,
            wave_wind: self.wave_wind,
            moisture: self.moisture,
            pools: self.pools,
            mist: self.mist,
            scattering: self.scattering,
            soil: self.soil.save_state(),
        }
    }

    pub(crate) fn restore_state(&mut self, save: &WeatherSave, clouds: &mut Clouds) {
        self.seed = save.seed;
        self.tick = save.tick;
        self.remainder = u128::from(save.remainder);
        self.mode = Mode::Natural(match save.front {
            Some(front) => Front {
                start: front.start,
                end: front.end,
                from: front.from,
                to: front.to,
            },
            None => {
                let moisture =
                    ((save.current.coverage - Conditions::CLEAR.coverage) / 0.75).clamp(0., 1.);
                Front::new(
                    save.seed,
                    save.tick,
                    if moisture.is_finite() { moisture } else { 0. },
                )
            }
        });
        self.paused = false;
        self.step = false;
        self.current = save.current.into();
        self.target = save.target.into();
        self.sway = save.sway;
        self.wave_wind = save.wave_wind;
        self.moisture = save.moisture;
        self.pools = save.pools;
        self.mist = save.mist;
        self.scattering = save.scattering;
        self.soil.restore_state(&save.soil);
        self.samples = default();
        self.steps = 0;
        self.update_clouds(clouds);
    }

    pub(crate) fn validate_save(save: &WeatherSave) -> Result<(), String> {
        if save.remainder >= 1_000_000_000 {
            return Err("invalid weather remainder".into());
        }
        if let Some(front) = save.front
            && (front.end <= front.start
                || front.start > save.tick
                || front.end - front.start > 100 * u64::from(HZ)
                || !(0.0..=1.0).contains(&front.from)
                || !(0.0..=1.0).contains(&front.to))
        {
            return Err("invalid weather front".into());
        }
        validate_conditions(&save.current, "current")?;
        validate_conditions(&save.target, "target")?;
        Soil::validate_save(&save.soil)?;
        Ok(())
    }

    pub(crate) fn wet_ground(&self, sand: bool) -> bool {
        self.soil.texels()[if sand { 0 } else { 4 }].x > 0.55
    }

    fn with_seed(seed: u64) -> Self {
        Self {
            seed,
            mode: Mode::Natural(Front::new(seed, 0, 0.)),
            paused: false,
            step: false,
            tick: 0,
            remainder: 0,
            target: Conditions::CLEAR,
            current: Conditions::CLEAR,
            sway: true,
            wave_wind: true,
            moisture: true,
            pools: true,
            mist: true,
            scattering: false,
            soil: default(),
            samples: default(),
            steps: 0,
        }
    }
}

impl From<Conditions> for ConditionsSave {
    fn from(value: Conditions) -> Self {
        Self {
            coverage: value.coverage,
            thickness: value.thickness,
            wind: value.wind,
            rain: value.rain,
            humidity: value.humidity,
        }
    }
}

impl From<ConditionsSave> for Conditions {
    fn from(value: ConditionsSave) -> Self {
        Self {
            coverage: value.coverage,
            thickness: value.thickness,
            wind: value.wind,
            rain: value.rain,
            humidity: value.humidity,
        }
    }
}

fn validate_conditions(value: &ConditionsSave, label: &str) -> Result<(), String> {
    let values = [
        value.coverage,
        value.thickness,
        value.wind,
        value.rain,
        value.humidity,
    ];
    if values.iter().any(|v| !v.is_finite())
        || !(0.0..=2.0).contains(&value.coverage)
        || !(0.0..=2.0).contains(&value.thickness)
        || !(0.0..=100.0).contains(&value.wind)
        || !(0.0..=1.0).contains(&value.rain)
        || !(0.0..=2.0).contains(&value.humidity)
    {
        return Err(format!("invalid {label} weather"));
    }
    Ok(())
}

#[derive(Clone, Copy, Default, PartialEq)]
pub(crate) struct Sample {
    pub gust: Vec4,
    pub rain: f32,
    pub cloud: Vec3,
}

impl Weather {
    #[cfg(feature = "debug-tools")]
    pub(crate) fn replay(&mut self, clouds: &mut Clouds) {
        // Keep the comparison settings, including wind direction and the floating origin.
        *self = Self {
            mode: Mode::TestStorm,
            sway: self.sway,
            wave_wind: self.wave_wind,
            moisture: self.moisture,
            pools: self.pools,
            mist: self.mist,
            scattering: self.scattering,
            ..Self::with_seed(self.seed)
        };
        clouds.displacement = default();
        clouds.paused = false;
        self.update_clouds(clouds);
    }

    #[cfg(feature = "debug-tools")]
    pub(crate) fn resume_natural(&mut self) {
        if !matches!(self.mode, Mode::Natural(_)) {
            let moisture =
                ((self.current.coverage - Conditions::CLEAR.coverage) / 0.75).clamp(0., 1.);
            self.mode = Mode::Natural(Front::new(self.seed, self.tick, moisture));
        }
    }

    #[cfg(feature = "debug-tools")]
    pub(crate) fn mode_label(&self) -> &'static str {
        match self.mode {
            Mode::Natural(_) => "Natural",
            Mode::Manual => "Manual",
            Mode::TestStorm => "Test storm",
        }
    }

    pub(crate) fn set_target(&mut self, target: Conditions) {
        self.mode = Mode::Manual;
        self.target = target;
    }

    #[cfg(test)]
    pub fn manual(&mut self, clouds: &Clouds, rain: f32) {
        self.current.coverage = clouds.coverage;
        self.current.wind = clouds.wind_speed;
        self.current.thickness = clouds.solar_strength;
        self.current.rain = rain;
        self.set_target(self.current);
    }

    /// Skip whole fronts at rest. Wind, rain and wetness ease into the new target.
    pub(crate) fn sleep(&mut self, seconds: f64) {
        if self.paused {
            return;
        }
        match &mut self.mode {
            Mode::Natural(front) => {
                self.tick += (seconds * f64::from(HZ)) as u64;
                while self.tick >= front.end {
                    *front = Front::new(self.seed, front.end, front.to);
                }
                self.target = front.conditions(self.seed, self.tick);
            }
            Mode::Manual => {}
            #[cfg(feature = "debug-tools")]
            Mode::TestStorm => {}
        }
    }

    pub(super) fn advance(&mut self, delta: Duration, clouds: &mut Clouds, sun: f32) {
        self.steps = if self.paused {
            usize::from(std::mem::take(&mut self.step))
        } else {
            self.remainder += delta.as_nanos() * u128::from(HZ);
            let ticks = self.remainder / 1_000_000_000;
            self.remainder %= 1_000_000_000;
            ticks.min(STEPS as u128) as usize
        };
        for i in 0..self.steps {
            self.advance_one(clouds);
            self.soil.advance(self.tick, self.current, sun);
            self.samples[i] = self.sample(clouds);
        }
    }

    pub(crate) fn sample(&self, clouds: &Clouds) -> Sample {
        let [plane, shape, _] = clouds.texels();
        Sample {
            gust: clouds.gust(),
            rain: self.current.rain,
            cloud: plane.xy().extend(shape.x),
        }
    }

    pub(crate) fn advance_one(&mut self, clouds: &mut Clouds) {
        self.tick += 1;
        match &mut self.mode {
            Mode::Natural(front) => self.target = front.conditions(self.seed, self.tick),
            Mode::Manual => {}
            #[cfg(feature = "debug-tools")]
            Mode::TestStorm => {
                let elapsed = self.tick as f32 / HZ as f32;
                self.target = Conditions::storm(elapsed);
                if elapsed >= 120. {
                    self.resume_natural();
                }
            }
        }
        self.current.follow(self.target);
        self.update_clouds(clouds);
        clouds.advance(1. / f64::from(HZ));
    }

    fn update_clouds(&self, clouds: &mut Clouds) {
        clouds.coverage = self.current.coverage;
        clouds.wind_speed = self.current.wind;
        clouds.solar_strength = self.current.thickness;
    }

    pub(crate) fn mist_depth(&self, sky: &Sky) -> f32 {
        if !self.mist {
            return 0.;
        }
        let elevation = sky.sun.direction.z;
        let low = 1. - smoothstep(0.12, 0.52, elevation.abs());
        let dew = smoothstep(0.35, 0.96, self.current.humidity);
        low * (0.15 + 0.45 * dew) + 0.14 * dew
    }

    pub(crate) fn shafts(&self, sky: &Sky) -> bool {
        self.scattering && self.mist_depth(sky) > 0.01 && sky.sun.intensity > 0.01
    }

    pub(super) fn apply(&self, sky: &mut Sky) {
        let overcast = smoothstep(0.48, 0.86, self.current.coverage) * self.current.thickness;
        // Clouds scatter a fraction of the lost daylight back into the sky.
        sky.ambient +=
            Vec3::new(0.22, 0.235, 0.38) * overcast * smoothstep(0., 0.55, sky.sun.direction.z);
        sky.zenith = sky.zenith.lerp(sky.horizon * 0.54, overcast);
        sky.stops -= 0.18 * overcast;
        sky.saturation -= 0.21 * overcast;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_preview_weather_keeps_wind_and_cloud_motion() {
        let mut weather = Weather::default();
        let mut clouds = Clouds::default();
        let mut clear = weather.current;
        clear.coverage = 0.3;
        weather.current = clear;
        weather.set_target(clear);
        let start = clouds.displacement;
        for _ in 0..10_000 {
            weather.advance_one(&mut clouds);
        }
        assert_eq!(weather.current, clear);
        assert_eq!(weather.current.rain, 0.);
        assert_ne!(clouds.displacement, start);
    }

    #[cfg(feature = "debug-tools")]
    #[test]
    fn replay_clears_history_without_moving_the_world_or_changing_effects() {
        let mut clouds = Clouds {
            origin: IVec2::new(-5120, 5120),
            wind_angle: 155.,
            ..default()
        };
        let mut weather = Weather {
            sway: false,
            mist: false,
            pools: false,
            scattering: true,
            ..default()
        };
        weather.replay(&mut clouds);
        let initial = (weather, clouds);
        for _ in 0..2701 {
            weather.advance(Duration::from_nanos(16_666_667), &mut clouds, 0.9);
        }
        assert!(weather.soil.texels()[0].x > 0.9);
        assert_ne!(clouds.gust(), initial.1.gust());
        weather.paused = true;
        clouds.paused = true;
        weather.replay(&mut clouds);
        assert!((weather, clouds) == initial);
        assert!(!weather.sway && !weather.mist && !weather.pools && weather.scattering);
        assert_eq!(clouds.origin, IVec2::new(-5120, 5120));
        assert_eq!(clouds.wind_angle, 155.);
        assert_eq!(clouds.coverage, 0.2);
    }

    #[test]
    fn mist_needs_low_light_or_humidity_and_shafts_need_sun() {
        let mut weather = Weather {
            scattering: true,
            ..default()
        };
        let mut sky = Sky::default();
        assert_eq!(weather.mist_depth(&sky), 0.);
        assert!(!weather.shafts(&sky));
        sky.sun.direction.z = 0.1;
        let clear = weather.mist_depth(&sky);
        weather.current.humidity = 1.;
        assert!(weather.mist_depth(&sky) > clear && weather.shafts(&sky));
        sky.sun.intensity = 0.;
        assert!(!weather.shafts(&sky));
        weather.mist = false;
        assert_eq!(weather.mist_depth(&sky), 0.);
    }

    #[cfg(feature = "debug-tools")]
    #[test]
    fn storm_replay_is_independent_of_frame_grouping_and_pause() {
        let run = |fps: u64| {
            let mut weather = Weather::default();
            let mut clouds = Clouds::default();
            weather.replay(&mut clouds);
            let mut past = Duration::ZERO;
            let mut samples = Vec::new();
            for frame in 1..=fps * 120 {
                let now = Duration::from_secs_f64(frame as f64 / fps as f64);
                weather.advance(now - past, &mut clouds, 0.9);
                past = now;
                if frame % (fps * 5) == 0 {
                    samples.push((weather.current, clouds.gust(), weather.soil.texels()));
                }
            }
            assert_eq!(weather.tick, 7200);
            assert_eq!(weather.mode_label(), "Natural");
            weather.paused = true;
            weather.advance(Duration::from_secs(10), &mut clouds, 0.9);
            assert_eq!(weather.tick, 7200);
            weather.step = true;
            weather.advance(Duration::ZERO, &mut clouds, 0.9);
            assert_eq!(weather.tick, 7201);
            samples
        };
        let replay = run(60);
        assert_eq!(replay, run(30));
        assert_eq!(replay, run(120));
        assert_eq!(replay[4].0.rain, 0.);
        assert!(replay[6].0.rain > 0.65);
        assert!(replay[10].0.rain > 0.99);
        assert!(replay[14].0.rain < 0.001 && replay[14].0.humidity > 0.95);
        assert!(replay[23].0.coverage < 0.21);
        assert_eq!(replay[1].2[0], Vec4::ZERO);
        let wet = replay[8].2[0];
        assert!(wet.x > 0.9 && wet.w > 0.3, "{wet:?}");
        assert!(replay[16].2[0].x > 0.6 && replay[16].2[0].w < replay[12].2[0].w);
    }

    #[test]
    fn long_term_rain_is_intermittent() {
        let mut wet = 0;
        let mut storms = 0;
        let seconds = 840 * 10;
        for seed in 0..16 {
            let mut front = Front::new(seed, 0, 0.);
            for second in 0..seconds {
                let rain = front.conditions(seed, second * u64::from(HZ)).rain;
                wet += u64::from(rain >= 0.15);
                storms += u64::from(rain >= 0.8);
            }
        }
        let samples = seconds * 16;
        println!("forecast seconds {samples}, wet {wet}, heavy {storms}");
        assert!((5..=18).contains(&(100 * wet / samples)));
        assert!(storms > 0 && storms < wet / 2);
    }

    #[test]
    fn natural_fronts_vary_by_seed_and_keep_rain_under_clouds() {
        let run = |seed, fps| {
            let mut weather = Weather::with_seed(seed);
            let mut clouds = Clouds::default();
            let mut samples = vec![];
            let mut past = Duration::ZERO;
            let mut previous = Conditions::CLEAR;
            for frame in 1..=fps * 600 {
                let now = Duration::from_secs_f64(frame as f64 / fps as f64);
                weather.advance(now - past, &mut clouds, 0.9);
                past = now;
                let current = weather.current;
                assert!((current.rain - previous.rain).abs() < 0.01);
                assert!((current.coverage - previous.coverage).abs() < 0.01);
                previous = current;
                if current.rain > 0.05 {
                    assert!(current.coverage > 0.65 && current.humidity > 0.70);
                    assert!(current.wind > Conditions::CLEAR.wind);
                }
                if frame % fps == 0 {
                    samples.push(current);
                }
            }
            samples
        };
        let forecast = run(42, 60);
        assert_eq!(forecast, run(42, 30));
        assert_ne!(forecast, run(43, 60));
        assert!(forecast.iter().any(|w| w.rain > 0.3));
        assert!(forecast.iter().skip(120).any(|w| w.rain == 0.));
    }

    #[cfg(feature = "debug-tools")]
    #[test]
    fn manual_weather_holds_until_natural_weather_resumes() {
        let mut weather = Weather::with_seed(42);
        let mut clouds = Clouds::default();
        weather.manual(&clouds, 0.3);
        let manual = weather.current;
        for _ in 0..120 * HZ {
            weather.advance_one(&mut clouds);
        }
        assert_eq!(weather.current, manual);
        assert_eq!(weather.mode_label(), "Manual");
        weather.resume_natural();
        assert_eq!(weather.mode_label(), "Natural");
        assert_eq!(weather.current, manual);
        for _ in 0..120 * HZ {
            weather.advance_one(&mut clouds);
        }
        assert_ne!(weather.current, manual);
    }
}

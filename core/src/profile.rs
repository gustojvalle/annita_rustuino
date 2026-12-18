//! Shot profiles: a list of phases, each controlling pressure or flow.
//!
//! Modelled on Gaggiuino's profiles. A phase moves its target from `start` to
//! `end` over `time_s` along a curve, caps the other quantity with
//! `restriction`, and ends when any of its stop conditions is met.
//!
//! Profiles are small (well under 1 KB as JSON), so the ESP32 can store and
//! run them itself; the app only has to send them.

use serde::{Deserialize, Serialize};

/// Upper bounds used by validation. Pressure above the sensor's 10 bar full
/// scale is allowed (up to the OPV) but the controller can't see it.
pub const MAX_PHASES: usize = 12;
pub const MAX_PRESSURE_BAR: f32 = 12.0;
pub const MAX_FLOW_ML_S: f32 = 10.0;
pub const MAX_NAME_LEN: usize = 40;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PhaseKind {
    /// Target is pressure (bar); `restriction` caps flow (ml/s).
    Pressure,
    /// Target is flow (ml/s); `restriction` caps pressure (bar).
    Flow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Curve {
    /// Jump straight to `end`.
    Instant,
    #[default]
    Linear,
    EaseIn,
    EaseOut,
    EaseInOut,
}

impl Curve {
    /// Map progress 0..1 to eased progress 0..1.
    pub fn apply(self, x: f32) -> f32 {
        let x = x.clamp(0.0, 1.0);
        match self {
            Curve::Instant => 1.0,
            Curve::Linear => x,
            Curve::EaseIn => x * x,
            Curve::EaseOut => 1.0 - (1.0 - x) * (1.0 - x),
            Curve::EaseInOut => {
                if x < 0.5 {
                    2.0 * x * x
                } else {
                    1.0 - 2.0 * (1.0 - x) * (1.0 - x)
                }
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Target {
    /// Starting value. `None` continues from the reading when the phase starts,
    /// so phases join smoothly.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<f32>,
    pub end: f32,
    #[serde(default)]
    pub curve: Curve,
    /// Time to go from `start` to `end`, s. 0 means reach `end` immediately.
    #[serde(default)]
    pub time_s: f32,
}

/// A phase ends as soon as any set condition is met.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct StopConditions {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time_s: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pressure_above: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pressure_below: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flow_above: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flow_below: Option<f32>,
    /// Weight in the cup since the shot started, g.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weight: Option<f32>,
    /// Water pumped during this phase, ml.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub water_pumped_ml: Option<f32>,
}

impl StopConditions {
    fn is_empty(&self) -> bool {
        *self == StopConditions::default()
    }

    fn values(&self) -> [Option<f32>; 7] {
        [
            self.time_s,
            self.pressure_above,
            self.pressure_below,
            self.flow_above,
            self.flow_below,
            self.weight,
            self.water_pumped_ml,
        ]
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Phase {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    pub kind: PhaseKind,
    pub target: Target,
    /// Cap on the other quantity: max flow (ml/s) in a pressure phase,
    /// max pressure (bar) in a flow phase. 0 means no cap.
    #[serde(default)]
    pub restriction: f32,
    #[serde(default)]
    pub stop: StopConditions,
}

/// Conditions that end the whole shot, whatever phase is running.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct GlobalStop {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time_s: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weight: Option<f32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    pub name: String,
    pub phases: Vec<Phase>,
    #[serde(default)]
    pub stop: GlobalStop,
}

impl Profile {
    /// Hold one pressure for the whole shot, with a flow cap (0 = none).
    pub fn constant_pressure(bar: f32, flow_restriction: f32) -> Profile {
        Profile {
            name: format!("{bar:.1} bar"),
            phases: vec![Phase {
                name: "Extraction".into(),
                kind: PhaseKind::Pressure,
                target: Target { start: Some(bar), end: bar, curve: Curve::Instant, time_s: 0.0 },
                restriction: flow_restriction,
                stop: StopConditions::default(),
            }],
            stop: GlobalStop::default(),
        }
    }

    /// Check the profile is safe and sensible to run. Every phase except the
    /// last needs a stop condition, or the phases after it could never run.
    pub fn validate(&self) -> Result<(), String> {
        if self.name.trim().is_empty() || self.name.chars().count() > MAX_NAME_LEN {
            return Err(format!("name must be 1-{MAX_NAME_LEN} characters"));
        }
        if self.phases.is_empty() || self.phases.len() > MAX_PHASES {
            return Err(format!("a profile needs 1-{MAX_PHASES} phases"));
        }
        let in_range = |v: f32, max: f32| v.is_finite() && (0.0..=max).contains(&v);
        for (i, phase) in self.phases.iter().enumerate() {
            let n = i + 1;
            if phase.name.chars().count() > MAX_NAME_LEN {
                return Err(format!("phase {n}: name longer than {MAX_NAME_LEN} characters"));
            }
            let (target_max, restriction_max, unit) = match phase.kind {
                PhaseKind::Pressure => (MAX_PRESSURE_BAR, MAX_FLOW_ML_S, "bar"),
                PhaseKind::Flow => (MAX_FLOW_ML_S, MAX_PRESSURE_BAR, "ml/s"),
            };
            let targets = [Some(phase.target.end), phase.target.start];
            if targets.iter().flatten().any(|&v| !in_range(v, target_max)) {
                return Err(format!("phase {n}: target must be 0-{target_max} {unit}"));
            }
            if !in_range(phase.target.time_s, 600.0) {
                return Err(format!("phase {n}: transition time must be 0-600 s"));
            }
            if !in_range(phase.restriction, restriction_max) {
                return Err(format!("phase {n}: restriction must be 0-{restriction_max}"));
            }
            if phase.stop.values().iter().flatten().any(|&v| !v.is_finite() || v < 0.0) {
                return Err(format!("phase {n}: stop conditions must be positive numbers"));
            }
            if phase.stop.is_empty() && n < self.phases.len() {
                return Err(format!("phase {n}: needs a stop condition (only the last phase may run until the switch is off)"));
            }
        }
        let globals = [self.stop.time_s, self.stop.weight];
        if globals.iter().flatten().any(|&v| !v.is_finite() || v <= 0.0) {
            return Err("shot stop conditions must be positive numbers".into());
        }
        Ok(())
    }
}

/// Built-in example profiles.
pub fn presets() -> Vec<Profile> {
    vec![
        Profile {
            name: "Classic 9 bar".into(),
            ..Profile::constant_pressure(9.0, 2.0)
        },
        Profile {
            name: "Preinfusion + decline".into(),
            phases: vec![
                Phase {
                    name: "Fill".into(),
                    kind: PhaseKind::Flow,
                    target: Target { start: Some(4.0), end: 4.0, curve: Curve::Instant, time_s: 0.0 },
                    restriction: 2.0,
                    stop: StopConditions { pressure_above: Some(1.5), time_s: Some(15.0), ..Default::default() },
                },
                Phase {
                    name: "Soak".into(),
                    kind: PhaseKind::Pressure,
                    target: Target { start: None, end: 2.0, curve: Curve::Linear, time_s: 1.0 },
                    restriction: 0.0,
                    stop: StopConditions { time_s: Some(5.0), ..Default::default() },
                },
                Phase {
                    name: "Ramp".into(),
                    kind: PhaseKind::Pressure,
                    target: Target { start: None, end: 9.0, curve: Curve::EaseOut, time_s: 4.0 },
                    restriction: 0.0,
                    stop: StopConditions { time_s: Some(4.0), ..Default::default() },
                },
                Phase {
                    name: "Decline".into(),
                    kind: PhaseKind::Pressure,
                    target: Target { start: Some(9.0), end: 6.0, curve: Curve::Linear, time_s: 20.0 },
                    restriction: 3.0,
                    stop: StopConditions { weight: Some(36.0), time_s: Some(25.0), ..Default::default() },
                },
            ],
            stop: GlobalStop { time_s: Some(60.0), weight: Some(40.0) },
        },
        Profile {
            name: "Flow 2 ml/s".into(),
            phases: vec![
                Phase {
                    name: "Fill".into(),
                    kind: PhaseKind::Flow,
                    target: Target { start: Some(4.0), end: 4.0, curve: Curve::Instant, time_s: 0.0 },
                    restriction: 3.0,
                    stop: StopConditions { pressure_above: Some(2.0), time_s: Some(12.0), ..Default::default() },
                },
                Phase {
                    name: "Extraction".into(),
                    kind: PhaseKind::Flow,
                    target: Target { start: None, end: 2.0, curve: Curve::Linear, time_s: 2.0 },
                    restriction: 9.0,
                    stop: StopConditions { weight: Some(36.0), ..Default::default() },
                },
            ],
            stop: GlobalStop { time_s: Some(60.0), weight: Some(40.0) },
        },
    ]
}

/// Readings the runner needs at each step.
#[derive(Debug, Clone, Copy, Default)]
pub struct Readings {
    pub pressure: f32,
    pub pump_flow: f32,
    /// Weight in the cup since the shot started, g.
    pub weight: f32,
    /// Water pumped since the shot started, ml.
    pub water_pumped: f32,
}

/// What the pump controller should do right now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Setpoint {
    pub phase: usize,
    pub kind: PhaseKind,
    pub target: f32,
    pub restriction: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Step {
    Run(Setpoint),
    /// All phases finished, or a shot stop condition was met.
    Done,
}

/// Runs a profile through a shot. Pure: time and readings are passed in.
#[derive(Debug, Clone)]
pub struct ProfileRunner {
    profile: Profile,
    phase: usize,
    phase_started_s: f32,
    phase_start_value: f32,
    phase_start_water: f32,
    started: bool,
}

impl ProfileRunner {
    pub fn new(profile: Profile) -> Self {
        ProfileRunner {
            profile,
            phase: 0,
            phase_started_s: 0.0,
            phase_start_value: 0.0,
            phase_start_water: 0.0,
            started: false,
        }
    }

    pub fn profile(&self) -> &Profile {
        &self.profile
    }

    /// `t` is seconds since the shot started.
    pub fn step(&mut self, t: f32, r: &Readings) -> Step {
        let global = &self.profile.stop;
        if global.time_s.is_some_and(|limit| t >= limit) || global.weight.is_some_and(|w| r.weight >= w) {
            return Step::Done;
        }
        if !self.started {
            self.started = true;
            self.enter_phase(0, t, r);
        }
        // Several phases can end on the same step; bounded by the phase count.
        for _ in 0..=self.profile.phases.len() {
            let Some(phase) = self.profile.phases.get(self.phase) else {
                return Step::Done;
            };
            if self.phase_should_stop(phase, t, r) {
                self.enter_phase(self.phase + 1, t, r);
                continue;
            }
            let elapsed = t - self.phase_started_s;
            let start = phase.target.start.unwrap_or(self.phase_start_value);
            let progress = if phase.target.time_s <= 0.0 { 1.0 } else { elapsed / phase.target.time_s };
            let target = start + (phase.target.end - start) * phase.target.curve.apply(progress);
            return Step::Run(Setpoint {
                phase: self.phase,
                kind: phase.kind,
                target,
                restriction: phase.restriction,
            });
        }
        Step::Done
    }

    fn enter_phase(&mut self, index: usize, t: f32, r: &Readings) {
        self.phase = index;
        self.phase_started_s = t;
        self.phase_start_water = r.water_pumped;
        if let Some(phase) = self.profile.phases.get(index) {
            self.phase_start_value = match phase.kind {
                PhaseKind::Pressure => r.pressure,
                PhaseKind::Flow => r.pump_flow,
            };
            let name = if phase.name.is_empty() { "unnamed" } else { phase.name.as_str() };
            log::info!("Profile phase {} ({})", index + 1, name);
        }
    }

    fn phase_should_stop(&self, phase: &Phase, t: f32, r: &Readings) -> bool {
        let s = &phase.stop;
        let elapsed = t - self.phase_started_s;
        let water = r.water_pumped - self.phase_start_water;
        s.time_s.is_some_and(|v| elapsed >= v)
            || s.pressure_above.is_some_and(|v| r.pressure >= v)
            || s.pressure_below.is_some_and(|v| r.pressure <= v)
            || s.flow_above.is_some_and(|v| r.pump_flow >= v)
            || s.flow_below.is_some_and(|v| r.pump_flow <= v)
            || s.weight.is_some_and(|v| r.weight >= v)
            || s.water_pumped_ml.is_some_and(|v| water >= v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn readings(pressure: f32) -> Readings {
        Readings { pressure, ..Default::default() }
    }

    fn run(step: Step) -> Setpoint {
        match step {
            Step::Run(s) => s,
            Step::Done => panic!("expected a running phase"),
        }
    }

    #[test]
    fn presets_are_valid() {
        for p in presets() {
            p.validate().unwrap_or_else(|e| panic!("{}: {e}", p.name));
        }
    }

    #[test]
    fn curves_hit_their_endpoints() {
        for c in [Curve::Linear, Curve::EaseIn, Curve::EaseOut, Curve::EaseInOut] {
            assert_eq!(c.apply(0.0), 0.0, "{c:?}");
            assert_eq!(c.apply(1.0), 1.0, "{c:?}");
        }
        assert_eq!(Curve::Instant.apply(0.0), 1.0);
        assert!(Curve::EaseIn.apply(0.5) < 0.5 && Curve::EaseOut.apply(0.5) > 0.5);
    }

    #[test]
    fn constant_profile_matches_old_fixed_target() {
        let mut r = ProfileRunner::new(Profile::constant_pressure(9.0, 2.0));
        let s = run(r.step(0.0, &readings(0.0)));
        assert_eq!((s.kind, s.target, s.restriction), (PhaseKind::Pressure, 9.0, 2.0));
        assert_eq!(run(r.step(100.0, &readings(9.0))).target, 9.0, "no stop: runs until switch off");
    }

    #[test]
    fn linear_ramp_interpolates_over_time() {
        let mut p = Profile::constant_pressure(0.0, 0.0);
        p.phases[0].target = Target { start: Some(3.0), end: 9.0, curve: Curve::Linear, time_s: 6.0 };
        let mut r = ProfileRunner::new(p);
        assert_eq!(run(r.step(0.0, &readings(0.0))).target, 3.0);
        assert_eq!(run(r.step(3.0, &readings(0.0))).target, 6.0);
        assert_eq!(run(r.step(10.0, &readings(0.0))).target, 9.0, "holds end after the ramp");
    }

    #[test]
    fn start_none_continues_from_reading() {
        let preset = &presets()[1];
        let mut r = ProfileRunner::new(preset.clone());
        run(r.step(0.0, &readings(0.0)));
        // Fill ends when pressure passes 1.5; Soak starts from that reading.
        let s = run(r.step(5.0, &readings(1.6)));
        assert_eq!(s.phase, 1);
        assert!((s.target - 1.6).abs() < 1e-6, "soak starts at current pressure, got {}", s.target);
    }

    #[test]
    fn phases_advance_on_time_and_weight() {
        let mut r = ProfileRunner::new(presets()[1].clone());
        run(r.step(0.0, &readings(0.0)));
        assert_eq!(run(r.step(1.0, &readings(1.6))).phase, 1); // pressure_above
        assert_eq!(run(r.step(6.1, &readings(2.0))).phase, 2); // soak 5 s
        assert_eq!(run(r.step(10.2, &readings(9.0))).phase, 3); // ramp 4 s
        let heavy = Readings { pressure: 7.0, weight: 36.5, ..Default::default() };
        assert_eq!(r.step(15.0, &heavy), Step::Done, "decline stops at 36 g, last phase");
    }

    #[test]
    fn global_stop_ends_shot() {
        let mut p = Profile::constant_pressure(9.0, 0.0);
        p.stop = GlobalStop { time_s: Some(30.0), weight: Some(40.0) };
        let mut r = ProfileRunner::new(p);
        run(r.step(0.0, &readings(0.0)));
        assert_eq!(r.step(30.0, &readings(9.0)), Step::Done);
        let mut r2 = r.clone();
        r2.started = false;
        let w = Readings { weight: 41.0, ..Default::default() };
        assert_eq!(r2.step(1.0, &w), Step::Done);
    }

    #[test]
    fn water_pumped_is_per_phase() {
        let mut p = Profile::constant_pressure(2.0, 0.0);
        p.phases[0].stop.water_pumped_ml = Some(10.0);
        p.phases.push(Phase { name: "Two".into(), ..p.phases[0].clone() });
        let mut r = ProfileRunner::new(p);
        let at = |w: f32| Readings { water_pumped: w, ..Default::default() };
        run(r.step(0.0, &at(0.0)));
        assert_eq!(run(r.step(1.0, &at(10.0))).phase, 1);
        assert_eq!(run(r.step(2.0, &at(15.0))).phase, 1, "second phase counts from 10 ml");
        assert_eq!(r.step(3.0, &at(20.0)), Step::Done);
    }

    #[test]
    fn validation_rejects_bad_profiles() {
        let ok = Profile::constant_pressure(9.0, 2.0);
        assert!(ok.validate().is_ok());

        let mut too_high = ok.clone();
        too_high.phases[0].target.end = 15.0;
        assert!(too_high.validate().is_err());

        let mut nan = ok.clone();
        nan.phases[0].restriction = f32::NAN;
        assert!(nan.validate().is_err());

        let mut endless_middle = ok.clone();
        endless_middle.phases.push(ok.phases[0].clone());
        assert!(endless_middle.validate().is_err(), "first phase has no stop");

        let mut empty = ok.clone();
        empty.phases.clear();
        assert!(empty.validate().is_err());
    }

    #[test]
    fn json_round_trip_and_size() {
        for p in presets() {
            let json = serde_json::to_string(&p).unwrap();
            assert!(json.len() < 1024, "{} is {} bytes", p.name, json.len());
            let back: Profile = serde_json::from_str(&json).unwrap();
            assert_eq!(back, p);
        }
    }
}

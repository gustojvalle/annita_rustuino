//! Shot control as a non-blocking state machine.
//!
//! Call [`Controller::tick`] every [`TICK_PERIOD`]. It reads the brew switch,
//! runs the pump controller while brewing, and returns a snapshot whenever one
//! should be sent to the app. Nothing here blocks, so BLE stays responsive.

use std::time::Duration;

use crate::clock::Instant;

use serde::{Deserialize, Serialize};

use crate::{
    io::MachineIo,
    profile::{presets, PhaseKind, Profile, ProfileRunner, Readings, Setpoint, Step},
    pump::{flow_control_power, pressure_control_power},
    snapshot::EspressoStateSnapshot,
};

/// Control loop period. Kept above the MAX6675's ~220 ms conversion time:
/// reading it faster restarts the conversion and the temperature never updates.
pub const TICK_PERIOD: Duration = Duration::from_millis(250);
/// While idle, publish a snapshot every this many ticks (1 s).
const IDLE_PUBLISH_EVERY: u32 = 4;
/// Snapshots kept for the current shot (~30 s at `TICK_PERIOD`).
pub const MAX_SNAPSHOTS: usize = 120;

#[derive(Debug, PartialEq)]
pub enum EspressoType {
    Double,
    Lungo,
    Single,
    Ristretto,
}

#[derive(Debug, PartialEq)]
pub enum InitialisationType {
    AnalogButton,
    Program,
}

#[derive(Debug)]
pub struct ShotConfig {
    pub grains_weight_in: f32,
    pub espresso_yield: Option<f32>,
    pub override_final_weight: Option<f32>,
    pub override_shot_time: Option<u32>,
}

impl Default for ShotConfig {
    fn default() -> Self {
        ShotConfig {
            grains_weight_in: 16.0,
            espresso_yield: Some(2.0),
            override_final_weight: None,
            override_shot_time: None,
        }
    }
}

#[derive(Debug)]
pub struct EspressoConfig {
    pub initialisation_type: InitialisationType,
    pub shot_config: ShotConfig,
    /// Profile run by the next shot.
    pub profile: Profile,
}

impl Default for EspressoConfig {
    fn default() -> Self {
        EspressoConfig {
            initialisation_type: InitialisationType::AnalogButton,
            shot_config: ShotConfig::default(),
            // "Classic 9 bar": the same fixed 9 bar / 2 ml/s shot as before profiles.
            profile: presets().swap_remove(0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShotState {
    #[default]
    Idle,
    Brewing,
    /// A sensor failed mid-shot. Pump and valve are off; waits for the brew
    /// switch to be turned off before another shot can start.
    Aborted,
    /// The profile finished, or the shot was stopped from the app. Pump and
    /// valve are off; waits for the brew switch to be turned off.
    Finished,
}

/// Start/stop requests from the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShotCommand {
    Start,
    Stop,
}

/// What started the running shot; decides what the brew switch does to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ShotSource {
    /// Brew switch on: the shot runs while the switch stays on.
    Switch,
    /// App "start": the switch isn't holding it, but moving the switch
    /// either way stops it (the hand on the machine wins).
    App,
}

pub struct Controller {
    pub config: EspressoConfig,
    state: ShotState,
    shot_started: Option<Instant>,
    history: Vec<EspressoStateSnapshot>,
    idle_ticks: u32,
    pump_power: u8,
    runner: Option<ProfileRunner>,
    setpoint: Option<Setpoint>,
    /// Estimated weight in the cup this shot (integrated exit flow), g.
    weight: f32,
    /// Water pumped this shot, ml.
    water_pumped: f32,
    source: ShotSource,
    /// Brew switch at the last tick, to see it move during an app shot.
    last_switch: Option<bool>,
    /// The state changed outside a brewing tick: publish on the next tick
    /// even when idle, so the app sees it at once.
    publish_now: bool,
}

impl Controller {
    pub fn new(config: EspressoConfig) -> Self {
        Controller {
            config,
            state: ShotState::Idle,
            shot_started: None,
            history: Vec::new(),
            idle_ticks: 0,
            pump_power: 0,
            runner: None,
            setpoint: None,
            weight: 0.0,
            water_pumped: 0.0,
            source: ShotSource::Switch,
            last_switch: None,
            publish_now: false,
        }
    }

    /// A start/stop request from the app. `Ok` means it was done (stopping
    /// when nothing runs is fine); `Err` says why not.
    pub fn command(&mut self, command: ShotCommand, io: &mut impl MachineIo) -> Result<(), String> {
        match command {
            ShotCommand::Start => {
                if matches!(self.state, ShotState::Finished | ShotState::Aborted) && !io.brew_switch() {
                    // The tick would make this Idle anyway; don't make the app wait for it.
                    self.state = ShotState::Idle;
                }
                match self.state {
                    ShotState::Idle => {
                        log::info!("Shot started from the app");
                        self.last_switch = Some(io.brew_switch());
                        self.start(io, ShotSource::App);
                        Ok(())
                    }
                    ShotState::Brewing => Err("a shot is already running".into()),
                    ShotState::Finished | ShotState::Aborted => {
                        Err("the brew switch is still on: turn it off before starting from the app".into())
                    }
                }
            }
            ShotCommand::Stop => {
                if self.state == ShotState::Brewing {
                    log::info!("Shot stopped from the app");
                    self.stop(io, ShotState::Finished);
                }
                Ok(())
            }
        }
    }

    /// Validate and store `profile` for the next shot.
    pub fn set_profile(&mut self, profile: Profile) -> Result<(), String> {
        profile.validate()?;
        self.config.profile = profile;
        Ok(())
    }

    /// Like `set_profile`, but if a shot is running it switches to the new
    /// profile immediately, starting from its first phase. For interactive
    /// tuning (the simulator); the firmware should use `set_profile`.
    pub fn replace_profile_now(&mut self, profile: Profile) -> Result<(), String> {
        self.set_profile(profile)?;
        if self.state == ShotState::Brewing {
            log::info!("Switching to profile '{}' mid-shot", self.config.profile.name);
            self.runner = Some(ProfileRunner::new(self.config.profile.clone()));
        }
        Ok(())
    }

    /// Profile of the running shot, or the one the next shot will use.
    pub fn profile(&self) -> &Profile {
        match &self.runner {
            Some(r) if self.state == ShotState::Brewing => r.profile(),
            _ => &self.config.profile,
        }
    }

    /// Current phase and target, while brewing.
    pub fn setpoint(&self) -> Option<Setpoint> {
        self.setpoint
    }

    /// Estimated weight in the cup for the current/last shot, g.
    pub fn shot_weight(&self) -> f32 {
        self.weight
    }

    pub fn state(&self) -> ShotState {
        self.state
    }

    /// Snapshots of the current (or last) shot, oldest first.
    pub fn history(&self) -> &[EspressoStateSnapshot] {
        &self.history
    }

    /// Time since the current shot started, if brewing.
    pub fn shot_time(&self) -> Option<Duration> {
        match self.state {
            ShotState::Brewing => self.shot_started.map(|t| t.elapsed()),
            _ => None,
        }
    }

    /// Last pump power commanded (0..=PUMP_RANGE).
    pub fn pump_power(&self) -> u8 {
        self.pump_power
    }

    /// Run one control step. Returns a snapshot to publish, if any.
    pub fn tick(&mut self, io: &mut impl MachineIo) -> Option<EspressoStateSnapshot> {
        let switch_on = io.brew_switch();
        let switch_moved = self.last_switch.is_some_and(|last| last != switch_on);
        self.last_switch = Some(switch_on);
        match self.state {
            ShotState::Idle => {
                if switch_on && self.config.initialisation_type == InitialisationType::AnalogButton {
                    self.start(io, ShotSource::Switch);
                    self.brew_step(io)
                } else {
                    self.idle_step(io)
                }
            }
            ShotState::Brewing => match self.source {
                ShotSource::Switch if !switch_on => {
                    log::info!("Espresso finished");
                    self.stop(io, ShotState::Idle);
                    self.idle_step(io)
                }
                ShotSource::App if switch_moved => {
                    log::info!("Brew switch moved: stopping the shot started from the app");
                    let next = if switch_on { ShotState::Finished } else { ShotState::Idle };
                    self.stop(io, next);
                    self.idle_step(io)
                }
                _ => self.brew_step(io),
            },
            ShotState::Aborted | ShotState::Finished => {
                if !switch_on {
                    self.state = ShotState::Idle;
                }
                self.idle_step(io)
            }
        }
    }

    fn start(&mut self, io: &mut impl MachineIo, source: ShotSource) {
        self.source = source;
        log::info!("Starting espresso with profile '{}'", self.config.profile.name);
        self.history.clear();
        self.runner = Some(ProfileRunner::new(self.config.profile.clone()));
        self.weight = 0.0;
        self.water_pumped = 0.0;
        self.shot_started = Some(Instant::now());
        io.set_valve(true);
        self.state = ShotState::Brewing;
    }

    fn stop(&mut self, io: &mut impl MachineIo, next: ShotState) {
        self.setpoint = None;
        self.set_pump(io, 0);
        io.set_valve(false);
        self.state = next;
        self.publish_now = true;
    }

    fn set_pump(&mut self, io: &mut impl MachineIo, power: u8) {
        self.pump_power = power;
        io.set_pump_power(power);
    }

    fn brew_step(&mut self, io: &mut impl MachineIo) -> Option<EspressoStateSnapshot> {
        let mut snapshot = match EspressoStateSnapshot::read(io, self.history.last()) {
            Ok(s) => s,
            Err(e) => {
                log::error!("Aborting shot, failed to read sensors: {:?}", e);
                self.stop(io, ShotState::Aborted);
                return None;
            }
        };

        let dt = snapshot.elapsed_time_from_last_read.as_secs_f32();
        self.weight += snapshot.measured_flow.exit.max(0.0) * dt;
        self.water_pumped += snapshot.pump_flow.max(0.0) * dt;
        snapshot.estimated_weight = self.weight;

        let t = self.shot_started.map(|s| s.elapsed().as_secs_f32()).unwrap_or(0.0);
        let readings = Readings {
            pressure: snapshot.pressure,
            pump_flow: snapshot.pump_flow,
            weight: self.weight,
            water_pumped: self.water_pumped,
        };
        let step = match self.runner.as_mut() {
            Some(runner) => runner.step(t, &readings),
            None => Step::Done,
        };
        match step {
            Step::Run(setpoint) => {
                let power = match setpoint.kind {
                    PhaseKind::Pressure => {
                        pressure_control_power(&setpoint.target, &setpoint.restriction, &snapshot)
                    }
                    PhaseKind::Flow => {
                        flow_control_power(&setpoint.target, &setpoint.restriction, &snapshot)
                    }
                };
                self.setpoint = Some(setpoint);
                self.set_pump(io, power);
            }
            Step::Done => {
                log::info!("Profile finished at {:.1} s, {:.1} g", t, self.weight);
                self.stop(io, ShotState::Finished);
            }
        }

        snapshot.shot_state = self.state;
        snapshot.shot_time_s = Some(t);
        self.publish_now = false;
        self.history.push(snapshot.clone());
        if self.history.len() > MAX_SNAPSHOTS {
            let excess = self.history.len() - MAX_SNAPSHOTS;
            self.history.drain(..excess);
        }
        Some(snapshot)
    }

    fn idle_step(&mut self, io: &mut impl MachineIo) -> Option<EspressoStateSnapshot> {
        self.idle_ticks = self.idle_ticks.wrapping_add(1);
        if self.idle_ticks % IDLE_PUBLISH_EVERY != 0 && !self.publish_now {
            return None;
        }
        self.publish_now = false;
        match EspressoStateSnapshot::read(io, None) {
            Ok(mut s) => {
                s.shot_state = self.state;
                Some(s)
            }
            Err(e) => {
                log::warn!("Failed to read idle snapshot: {:?}", e);
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::snapshot::Flow;
    use anyhow::{anyhow, Result};

    #[derive(Default)]
    struct FakeIo {
        switch: bool,
        pressure: f32,
        temp_fails: bool,
        pump: u8,
        valve: bool,
    }

    impl MachineIo for FakeIo {
        fn read_pressure(&mut self) -> Result<f32> {
            Ok(self.pressure)
        }
        fn read_boiler_temp(&mut self) -> Result<f32> {
            if self.temp_fails {
                Err(anyhow!("thermocouple open"))
            } else {
                Ok(93.0)
            }
        }
        fn read_flow(&mut self) -> Result<Flow> {
            Ok(Flow { enter: 0.0, exit: 0.0 })
        }
        fn brew_switch(&mut self) -> bool {
            self.switch
        }
        fn set_pump_power(&mut self, power: u8) {
            self.pump = power;
        }
        fn set_valve(&mut self, open: bool) {
            self.valve = open;
        }
        fn pump_clicks_per_second(&mut self) -> i32 {
            0
        }
    }

    #[test]
    fn switch_on_starts_shot_and_runs_pump() {
        let mut io = FakeIo { switch: true, ..Default::default() };
        let mut c = Controller::new(EspressoConfig::default());
        assert!(c.tick(&mut io).is_some(), "brewing publishes every tick");
        assert_eq!(c.state(), ShotState::Brewing);
        assert!(io.valve);
        assert!(io.pump > 0, "pump runs when below target pressure");
    }

    #[test]
    fn switch_off_stops_pump_and_valve() {
        let mut io = FakeIo { switch: true, ..Default::default() };
        let mut c = Controller::new(EspressoConfig::default());
        c.tick(&mut io);
        io.switch = false;
        c.tick(&mut io);
        assert_eq!(c.state(), ShotState::Idle);
        assert_eq!(io.pump, 0);
        assert!(!io.valve);
    }

    #[test]
    fn sensor_failure_aborts_and_waits_for_switch_off() {
        let mut io = FakeIo { switch: true, ..Default::default() };
        let mut c = Controller::new(EspressoConfig::default());
        c.tick(&mut io);
        io.temp_fails = true;
        c.tick(&mut io);
        assert_eq!(c.state(), ShotState::Aborted);
        assert_eq!(io.pump, 0);
        assert!(!io.valve);

        // Switch still on and sensor fixed: must not restart by itself.
        io.temp_fails = false;
        c.tick(&mut io);
        assert_eq!(c.state(), ShotState::Aborted);

        io.switch = false;
        c.tick(&mut io);
        io.switch = true;
        c.tick(&mut io);
        assert_eq!(c.state(), ShotState::Brewing);
    }

    #[test]
    fn finished_profile_stops_and_waits_for_switch_off() {
        use crate::profile::StopConditions;
        let mut io = FakeIo { switch: true, ..Default::default() };
        let mut c = Controller::new(EspressoConfig::default());
        let mut p = Profile::constant_pressure(9.0, 0.0);
        p.phases[0].stop = StopConditions { pressure_below: Some(5.0), ..Default::default() };
        c.set_profile(p).unwrap();

        c.tick(&mut io); // pressure 0 <= 5: the only phase ends at once
        assert_eq!(c.state(), ShotState::Finished);
        assert_eq!(io.pump, 0);
        assert!(!io.valve);

        c.tick(&mut io);
        assert_eq!(c.state(), ShotState::Finished, "no restart while switch is on");
        io.switch = false;
        c.tick(&mut io);
        assert_eq!(c.state(), ShotState::Idle);
    }

    #[test]
    fn app_start_runs_with_the_switch_off_and_app_stop_ends_it() {
        let mut io = FakeIo::default();
        let mut c = Controller::new(EspressoConfig::default());
        c.tick(&mut io);
        c.command(ShotCommand::Start, &mut io).unwrap();
        assert_eq!(c.state(), ShotState::Brewing);
        assert!(io.valve);
        for _ in 0..3 {
            let s = c.tick(&mut io).expect("brewing publishes every tick");
            assert_eq!(s.shot_state, ShotState::Brewing);
            assert!(s.shot_time_s.is_some());
        }
        assert!(io.pump > 0, "switch off does not stop an app shot");

        c.command(ShotCommand::Stop, &mut io).unwrap();
        assert_eq!(c.state(), ShotState::Finished);
        assert_eq!(io.pump, 0);
        assert!(!io.valve, "valve released: the group vents");
        let s = c.tick(&mut io).expect("state change is published at once");
        assert_eq!(s.shot_state, ShotState::Idle, "switch is off, so ready again");
    }

    #[test]
    fn moving_the_switch_stops_an_app_shot() {
        let mut io = FakeIo::default();
        let mut c = Controller::new(EspressoConfig::default());
        c.command(ShotCommand::Start, &mut io).unwrap();
        c.tick(&mut io);
        io.switch = true; // someone flips the switch on the machine
        c.tick(&mut io);
        assert_eq!(c.state(), ShotState::Finished, "stopped, waits for the switch to go off");
        assert_eq!(io.pump, 0);
        assert!(!io.valve);
        c.tick(&mut io);
        assert_eq!(c.state(), ShotState::Finished, "no restart while the switch is on");
        io.switch = false;
        c.tick(&mut io);
        assert_eq!(c.state(), ShotState::Idle);
    }

    #[test]
    fn app_stop_ends_a_switch_shot_until_the_switch_goes_off() {
        let mut io = FakeIo { switch: true, ..Default::default() };
        let mut c = Controller::new(EspressoConfig::default());
        c.tick(&mut io);
        assert_eq!(c.state(), ShotState::Brewing);
        c.command(ShotCommand::Stop, &mut io).unwrap();
        assert_eq!(c.state(), ShotState::Finished);
        assert!(!io.valve);
        c.tick(&mut io);
        assert_eq!(c.state(), ShotState::Finished, "switch still on: no restart");
        assert!(c.command(ShotCommand::Start, &mut io).is_err(), "app can't start while the switch is on");
        io.switch = false;
        c.tick(&mut io);
        io.switch = true;
        c.tick(&mut io);
        assert_eq!(c.state(), ShotState::Brewing, "the switch works normally again");
    }

    #[test]
    fn app_start_while_brewing_is_refused_and_stop_when_idle_is_fine() {
        let mut io = FakeIo { switch: true, ..Default::default() };
        let mut c = Controller::new(EspressoConfig::default());
        c.tick(&mut io);
        assert_eq!(c.command(ShotCommand::Start, &mut io).unwrap_err(), "a shot is already running");
        let mut idle = Controller::new(EspressoConfig::default());
        let mut io = FakeIo::default();
        assert!(idle.command(ShotCommand::Stop, &mut io).is_ok());
        assert_eq!(idle.state(), ShotState::Idle);
    }

    #[test]
    fn app_can_start_again_right_after_a_finished_app_shot() {
        let mut io = FakeIo::default();
        let mut c = Controller::new(EspressoConfig::default());
        c.command(ShotCommand::Start, &mut io).unwrap();
        c.command(ShotCommand::Stop, &mut io).unwrap();
        assert_eq!(c.state(), ShotState::Finished);
        // No tick in between: the switch is off, so this is allowed.
        c.command(ShotCommand::Start, &mut io).unwrap();
        assert_eq!(c.state(), ShotState::Brewing);
    }

    #[test]
    fn sensor_failure_aborts_an_app_shot() {
        let mut io = FakeIo::default();
        let mut c = Controller::new(EspressoConfig::default());
        c.command(ShotCommand::Start, &mut io).unwrap();
        io.temp_fails = true;
        c.tick(&mut io);
        assert_eq!(c.state(), ShotState::Aborted);
        assert_eq!(io.pump, 0);
        assert!(!io.valve);
    }

    #[test]
    fn invalid_profile_is_rejected() {
        let mut c = Controller::new(EspressoConfig::default());
        let mut p = Profile::constant_pressure(9.0, 0.0);
        p.phases[0].target.end = 50.0;
        assert!(c.set_profile(p).is_err());
        assert_eq!(c.profile().name, "Classic 9 bar");
    }

    #[test]
    fn idle_publishes_once_per_second() {
        let mut io = FakeIo::default();
        let mut c = Controller::new(EspressoConfig::default());
        let published = (0..8).filter(|_| c.tick(&mut io).is_some()).count();
        assert_eq!(published, 2);
    }

    #[test]
    fn history_is_bounded() {
        let mut io = FakeIo { switch: true, ..Default::default() };
        let mut c = Controller::new(EspressoConfig::default());
        for _ in 0..(MAX_SNAPSHOTS + 10) {
            c.tick(&mut io);
        }
        assert_eq!(c.history().len(), MAX_SNAPSHOTS);
    }
}

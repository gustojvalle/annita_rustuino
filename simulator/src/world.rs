//! The simulated machine plus the firmware's controller and its BLE
//! characteristics, stepped in real time by the desktop binary or by the
//! WebAssembly build on the website.

use std::collections::VecDeque;
use std::time::Duration;

use annita_core::ble_protocol::{
    apply_profile_upload, apply_shot_command, ChunkAssembler, ProfileStatus,
};
use annita_core::clock::Instant;
use annita_core::profile::{presets, PhaseKind, Profile};
use annita_core::shot::{Controller, EspressoConfig, TICK_PERIOD};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::ble::{BleEmulator, CharacteristicInfo};
use crate::logs::LOGS;
use crate::machine::SimMachine;

/// Physics step.
pub const STEP: Duration = Duration::from_millis(10);
/// Chart samples kept (one per tick: 120 s).
const MAX_CHART_POINTS: usize = 480;

#[derive(Debug, Clone, Serialize)]
pub struct ChartPoint {
    pub t: f32,
    pub pressure: f32,
    pub pump_flow: f32,
    pub puck_flow: f32,
    pub weight: f32,
    pub temp: f32,
    pub power: u8,
    /// Profile target while brewing (one of the two, by phase kind).
    pub target_pressure: Option<f32>,
    pub target_flow: Option<f32>,
}

pub struct World {
    pub machine: SimMachine,
    pub controller: Controller,
    /// Last snapshot the firmware published (what the app would receive).
    pub last_published: Option<serde_json::Value>,
    pub chart: VecDeque<ChartPoint>,
    pub started: Instant,
    /// Physics steps run so far (the controller ticks every 25th).
    step_count: u32,
    /// Values behind the "Simple" one-phase profile the sliders edit.
    pub simple_target: f32,
    pub simple_restriction: f32,
    /// Emulated BLE characteristics (what the app sees in dev mode).
    pub ble: BleEmulator,
    pub profile_assembler: ChunkAssembler,
    /// Reassembled profile uploads, handled on the next tick like the firmware does.
    pub profile_inbox: VecDeque<Result<Vec<u8>, String>>,
    /// Start/stop writes from the app, handled on the next tick like the firmware does.
    pub command_inbox: VecDeque<Vec<u8>>,
}

impl World {
    /// Same as the firmware's main loop: apply uploads, notify the status.
    pub fn new() -> Self {
        let machine = SimMachine::new();
        let controller = Controller::new(EspressoConfig::default());
        let mut ble = BleEmulator::new();
        ble.set_value(
            "shot_profile",
            ProfileStatus::ok(&controller.config.profile.name).to_json(),
        );
        ble.set_value(
            "machine_configuration",
            machine_configuration_json(&machine),
        );
        ble.set_value(
            "snapshot_state",
            b"initializing snapshot no measures yet".to_vec(),
        );
        ble.set_value("shot_control", br#"{"ok":true,"state":"idle"}"#.to_vec());
        World {
            machine,
            controller,
            last_published: None,
            chart: VecDeque::new(),
            started: Instant::now(),
            step_count: 0,
            simple_target: 9.0,
            simple_restriction: 2.0,
            ble,
            profile_assembler: ChunkAssembler::new(),
            profile_inbox: VecDeque::new(),
            command_inbox: VecDeque::new(),
        }
    }

    /// Advance by one physics step (STEP); every 250 ms of steps the
    /// firmware's controller ticks, as on the machine.
    pub fn step(&mut self) {
        let steps_per_tick = (TICK_PERIOD.as_millis() / STEP.as_millis()) as u32;
        if self.step_count % steps_per_tick == 0 {
            self.control_tick();
        }
        self.step_count = self.step_count.wrapping_add(1);
        self.machine.step(STEP.as_secs_f32());
    }

    fn control_tick(&mut self) {
        self.handle_profile_uploads();
        self.handle_shot_commands();
        let published = self.controller.tick(&mut self.machine);
        if let Some(snapshot) = published {
            self.last_published = serde_json::to_value(&snapshot).ok();
            if let Ok(json) = serde_json::to_vec(&snapshot) {
                self.ble.notify("snapshot_state", json);
            }
        }
        let t = self.started.elapsed().as_secs_f32();
        let setpoint = self.controller.setpoint();
        let target_of = |kind: PhaseKind| setpoint.filter(|s| s.kind == kind).map(|s| s.target);
        let p = &self.machine.physics;
        let point = ChartPoint {
            t,
            pressure: p.pressure,
            pump_flow: p.pump_flow,
            puck_flow: p.puck_flow,
            weight: p.cup_weight,
            temp: p.boiler_temp,
            power: p.pump_power,
            target_pressure: target_of(PhaseKind::Pressure),
            target_flow: target_of(PhaseKind::Flow),
        };
        self.chart.push_back(point);
        while self.chart.len() > MAX_CHART_POINTS {
            self.chart.pop_front();
        }
    }

    fn handle_profile_uploads(&mut self) {
        while let Some(upload) = self.profile_inbox.pop_front() {
            // The simulator keeps profiles in memory; "saving" always succeeds.
            let status = apply_profile_upload(&mut self.controller, upload, |_| Ok(()));
            self.ble.notify("shot_profile", status.to_json());
        }
    }

    /// Same as the firmware's main loop: apply start/stop, notify the result.
    fn handle_shot_commands(&mut self) {
        while let Some(bytes) = self.command_inbox.pop_front() {
            let status = apply_shot_command(&mut self.controller, &mut self.machine, &bytes);
            self.ble.notify("shot_control", status.to_json());
        }
    }

    /// Apply a UI control (the simulator page's buttons and sliders).
    pub fn apply(&mut self, c: Control) -> Result<(), String> {
        let m = &mut self.machine;
        if let Some(v) = c.brew_switch {
            m.inputs.brew_switch = v;
        }
        if let Some(v) = c.grind {
            m.inputs.grind = v.clamp(0.0, 1.0);
        }
        if let Some(v) = c.fault_thermocouple {
            m.inputs.fault_thermocouple = v;
        }
        if let Some(v) = c.fault_pressure_sensor {
            m.inputs.fault_pressure_sensor = v;
        }
        if let Some(v) = c.fault_no_zero_cross {
            m.inputs.fault_no_zero_cross = v;
        }
        if let Some(v) = c.boiler_temp {
            m.set_boiler_temp(v.clamp(0.0, 130.0));
        }
        if c.new_shot == Some(true) {
            m.new_shot();
        }
        // Profile changes apply at once, even mid-shot (restarting at phase 1),
        // so you can tune while watching the chart.
        if c.flow_restriction.is_some() || c.target_pressure.is_some() {
            if let Some(v) = c.flow_restriction {
                self.simple_restriction = v.clamp(0.0, 10.0);
            }
            if let Some(v) = c.target_pressure {
                self.simple_target = v.clamp(0.0, 12.0);
            }
            let profile = Profile {
                name: "Simple".into(),
                ..Profile::constant_pressure(self.simple_target, self.simple_restriction)
            };
            self.controller.replace_profile_now(profile)?;
        }
        if let Some(name) = c.preset {
            let profile = presets()
                .into_iter()
                .find(|p| p.name == name)
                .ok_or_else(|| format!("no preset named '{name}'"))?;
            self.controller.replace_profile_now(profile)?;
        }
        if let Some(profile) = c.profile {
            self.controller.replace_profile_now(profile)?;
        }
        Ok(())
    }

    /// Everything the simulator page draws.
    pub fn state_json(&self) -> serde_json::Value {
        let logs: Vec<String> = LOGS
            .lock()
            .map(|l| l.iter().cloned().collect())
            .unwrap_or_default();
        json!({
            "inputs": self.machine.inputs,
            "physics": self.machine.physics,
            "controller": {
                "state": self.controller.state(),
                "shot_time": self.controller.shot_time().map(|d| d.as_secs_f32()),
                "pump_power": self.controller.pump_power(),
                "shot_weight": self.controller.shot_weight(),
                "setpoint": self.controller.setpoint().map(|s| json!({
                    "phase": s.phase,
                    "kind": s.kind,
                    "target": s.target,
                    "restriction": s.restriction,
                })),
                "profile": self.controller.profile(),
            },
            "simple": { "target_pressure": self.simple_target, "flow_restriction": self.simple_restriction },
            "presets": presets().into_iter().map(|p| p.name).collect::<Vec<_>>(),
            "published": self.last_published,
            "chart": self.chart,
            "logs": logs,
        })
    }

    /// A write to an emulated characteristic: what the firmware's on_write does.
    pub fn ble_write(&mut self, info: &CharacteristicInfo, body: &[u8]) {
        match info.name {
            "shot_profile" => {
                let message = match self.profile_assembler.push(body) {
                    Ok(None) => return,
                    Ok(Some(bytes)) => Ok(bytes),
                    Err(e) => Err(e),
                };
                self.profile_inbox.push_back(message);
            }
            "shot_control" => {
                if self.command_inbox.len() >= 8 {
                    self.command_inbox.pop_front(); // the latest command (e.g. a stop) wins
                }
                self.command_inbox.push_back(body.to_vec());
            }
            "machine_configuration" => {
                // Firmware: {"led": bool} switches the onboard LED (which the
                // simulator doesn't draw). Other fields (e.g. "temperature") are
                // ignored. The valve is the shot controller's alone.
                log::info!(
                    "machine_configuration write: {}",
                    String::from_utf8_lossy(body)
                );
                #[derive(Deserialize)]
                struct Res {
                    led: Option<bool>,
                }
                match serde_json::from_slice::<Res>(body) {
                    Ok(Res { led: Some(led) }) => {
                        log::info!("Onboard LED {}", if led { "on" } else { "off" })
                    }
                    Ok(_) => {}
                    Err(e) => log::error!("Failed to deserialize JSON: {e:?}"),
                }
            }
            _ => {}
        }
    }
}

impl Default for World {
    fn default() -> Self {
        World::new()
    }
}

/// Controls on the simulator page; every field optional.
#[derive(Deserialize, Default)]
pub struct Control {
    pub brew_switch: Option<bool>,
    pub grind: Option<f32>,
    pub fault_thermocouple: Option<bool>,
    pub fault_pressure_sensor: Option<bool>,
    pub fault_no_zero_cross: Option<bool>,
    pub boiler_temp: Option<f32>,
    pub new_shot: Option<bool>,
    pub flow_restriction: Option<f32>,
    pub target_pressure: Option<f32>,
    pub preset: Option<String>,
    pub profile: Option<Profile>,
}

/// Value of `machine_configuration`, shaped like the firmware's
/// CoffeeMachineConfig (set once at boot, as on the ESP).
fn machine_configuration_json(machine: &SimMachine) -> String {
    serde_json::json!({
        "brew_temp_setpoint": 90,
        "is_steam": false,
        "mode": "ManualBrew",
        "machine_snapshot": {
            "boiler_temp": machine.physics.boiler_temp,
            "pump_state": 0.0,
            "valve_state": false,
            "brew_button": false,
            "steam_button": false,
            "steam_button_on_time": null,
        },
    })
    .to_string()
}
